//! Linux hidraw transport.

use super::{Transport, hex};
use crate::HalError;
use nix::errno::Errno;
use nix::poll::{PollFd, PollFlags, PollTimeout};
use std::fs::{File, OpenOptions};
use std::os::fd::{AsFd, AsRawFd, RawFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

/// `struct hidraw_devinfo`.
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct RawInfo {
    pub bustype: u32,
    pub vendor: i16,
    pub product: i16,
}

/// `struct hidraw_report_descriptor`.
#[repr(C)]
struct RawReportDescriptor {
    size: u32,
    value: [u8; 4096],
}

const HID_MAX_DESCRIPTOR_SIZE: usize = 4096;

mod sys {
    use super::{RawInfo, RawReportDescriptor};
    use nix::{ioctl_read, ioctl_readwrite_buf};

    ioctl_read!(hidiocgrdescsize, b'H', 0x01, libc_int);
    ioctl_read!(hidiocgrdesc, b'H', 0x02, RawReportDescriptor);
    ioctl_read!(hidiocgrawinfo, b'H', 0x03, RawInfo);
    ioctl_readwrite_buf!(hidiocsfeature, b'H', 0x06, u8);
    ioctl_readwrite_buf!(hidiocgfeature, b'H', 0x07, u8);

    #[allow(non_camel_case_types)]
    pub type libc_int = i32;
}

// Thin wrappers: the only `unsafe` in the crate lives here.

fn ioctl_set_feature(fd: RawFd, data: &mut [u8]) -> Result<usize, Errno> {
    // SAFETY: `fd` is an open hidraw descriptor owned by the caller and `data`
    // is a valid, exclusively borrowed buffer; the ioctl encodes `data.len()`
    // in the request so the kernel never accesses beyond it.
    unsafe { sys::hidiocsfeature(fd, data) }.map(|n| n as usize)
}

fn ioctl_get_feature(fd: RawFd, buf: &mut [u8]) -> Result<usize, Errno> {
    // SAFETY: as above; the kernel writes at most `buf.len()` bytes.
    unsafe { sys::hidiocgfeature(fd, buf) }.map(|n| n as usize)
}

fn ioctl_raw_info(fd: RawFd) -> Result<RawInfo, Errno> {
    let mut info = RawInfo::default();
    // SAFETY: `info` is a properly sized, writable `hidraw_devinfo`.
    unsafe { sys::hidiocgrawinfo(fd, &mut info) }?;
    Ok(info)
}

fn ioctl_report_descriptor(fd: RawFd) -> Result<Vec<u8>, Errno> {
    let mut size: i32 = 0;
    // SAFETY: `size` is a writable i32, as required by HIDIOCGRDESCSIZE.
    unsafe { sys::hidiocgrdescsize(fd, &mut size) }?;
    let mut desc = Box::new(RawReportDescriptor {
        size: size.max(0) as u32,
        value: [0; HID_MAX_DESCRIPTOR_SIZE],
    });
    // SAFETY: `desc` matches `struct hidraw_report_descriptor` (u32 size + 4096 bytes).
    unsafe { sys::hidiocgrdesc(fd, &mut *desc) }?;
    let n = (desc.size as usize).min(HID_MAX_DESCRIPTOR_SIZE);
    Ok(desc.value[..n].to_vec())
}

/// A hidraw character device opened read/write.
pub struct HidrawTransport {
    file: File,
    path: PathBuf,
    trace: bool,
}

impl HidrawTransport {
    /// Open `path` (e.g. `/dev/hidraw5`) read/write.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, HalError> {
        let path = path.as_ref().to_owned();
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(nix::libc::O_CLOEXEC)
            .open(&path)
            .map_err(|e| HalError::from_io(e, &path))?;
        let trace = std::env::var_os("TUXMOUSE_TRACE_HID").is_some_and(|v| v == "1");
        Ok(Self { file, path, trace })
    }

    /// Check read/write permission with access(2) without opening the device.
    pub fn check_access(path: impl AsRef<Path>) -> Result<(), HalError> {
        let path = path.as_ref();
        nix::unistd::access(
            path,
            nix::unistd::AccessFlags::R_OK | nix::unistd::AccessFlags::W_OK,
        )
        .map_err(|e| HalError::from_errno(e, path))
    }

    /// `(bustype, vendor_id, product_id)` from HIDIOCGRAWINFO.
    pub fn raw_info(&self) -> Result<(u32, u16, u16), HalError> {
        let i = ioctl_raw_info(self.file.as_raw_fd())
            .map_err(|e| HalError::from_errno(e, &self.path))?;
        Ok((i.bustype, i.vendor as u16, i.product as u16))
    }

    /// Raw HID report descriptor via HIDIOCGRDESC.
    pub fn report_descriptor(&self) -> Result<Vec<u8>, HalError> {
        ioctl_report_descriptor(self.file.as_raw_fd())
            .map_err(|e| HalError::from_errno(e, &self.path))
    }

    fn trace(&self, what: &str, data: &[u8]) {
        if self.trace {
            log::trace!("hid {} {} {}", self.path.display(), what, hex(data));
        }
    }
}

impl Transport for HidrawTransport {
    fn set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        if data.is_empty() {
            return Err(HalError::InvalidInput("empty feature report".into()));
        }
        self.trace("SET_FEATURE", data);
        let mut copy = data.to_vec();
        ioctl_set_feature(self.file.as_raw_fd(), &mut copy)
            .map(drop)
            .map_err(|e| HalError::from_errno(e, &self.path))
    }

    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        if buf.is_empty() {
            return Err(HalError::InvalidInput("empty feature buffer".into()));
        }
        let n = ioctl_get_feature(self.file.as_raw_fd(), buf)
            .map_err(|e| HalError::from_errno(e, &self.path))?;
        self.trace("GET_FEATURE", &buf[..n.min(buf.len())]);
        Ok(n)
    }

    fn read_input(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, HalError> {
        use std::io::Read;
        let timeout = if timeout_ms < 0 {
            PollTimeout::NONE
        } else {
            PollTimeout::try_from(timeout_ms).unwrap_or(PollTimeout::MAX)
        };
        loop {
            let mut fds = [PollFd::new(self.file.as_fd(), PollFlags::POLLIN)];
            match nix::poll::poll(&mut fds, timeout) {
                Ok(0) => return Err(HalError::Timeout),
                Ok(_) => {}
                Err(Errno::EINTR) => continue,
                Err(e) => return Err(HalError::from_errno(e, &self.path)),
            }
            let revents = fds[0].revents().unwrap_or(PollFlags::empty());
            if revents.intersects(PollFlags::POLLERR | PollFlags::POLLHUP | PollFlags::POLLNVAL)
                && !revents.contains(PollFlags::POLLIN)
            {
                return Err(HalError::Disconnected);
            }
            match (&self.file).read(buf) {
                Ok(n) => {
                    self.trace("INPUT", &buf[..n]);
                    return Ok(n);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(HalError::from_io(e, &self.path)),
            }
        }
    }

    fn describe(&self) -> String {
        format!("hidraw:{}", self.path.display())
    }
}
