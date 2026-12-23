//! HAL error type.

use std::path::PathBuf;

/// Errors produced by the hardware layer.
#[derive(Debug, thiserror::Error)]
pub enum HalError {
    #[error("I/O error: {0}")]
    Io(#[source] std::io::Error),
    #[error(
        "permission denied opening {path}: install the TuxMouse udev rule \
         (data/udev/70-tuxmouse.rules -> /usr/lib/udev/rules.d/) and replug the device, \
         or run `sudo udevadm control --reload && sudo udevadm trigger`"
    )]
    PermissionDenied { path: PathBuf },
    #[error("device not found")]
    NotFound,
    #[error("device disconnected")]
    Disconnected,
    #[error("timed out waiting for device")]
    Timeout,
    #[error("protocol error: {0}")]
    Protocol(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("invalid input: {0}")]
    InvalidInput(String),
}

impl HalError {
    /// Convert an errno from an operation on `path`.
    pub fn from_errno(e: nix::errno::Errno, path: &std::path::Path) -> Self {
        use nix::errno::Errno;
        match e {
            Errno::EACCES | Errno::EPERM => HalError::PermissionDenied {
                path: path.to_owned(),
            },
            // EPIPE is deliberately absent: it is a USB control stall, not an unplug,
            // and as `Io` it gets retried.
            Errno::ENODEV | Errno::ENXIO | Errno::ESHUTDOWN => HalError::Disconnected,
            Errno::ENOENT => HalError::NotFound,
            Errno::ETIMEDOUT => HalError::Timeout,
            other => HalError::Io(std::io::Error::from_raw_os_error(other as i32)),
        }
    }

    /// Convert an `io::Error` from an operation on `path`.
    pub fn from_io(e: std::io::Error, path: &std::path::Path) -> Self {
        match e.raw_os_error() {
            Some(code) => Self::from_errno(nix::errno::Errno::from_raw(code), path),
            None => match e.kind() {
                std::io::ErrorKind::NotFound => HalError::NotFound,
                _ => HalError::Io(e),
            },
        }
    }
}

impl From<std::io::Error> for HalError {
    fn from(e: std::io::Error) -> Self {
        Self::from_io(e, std::path::Path::new("<unknown>"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nix::errno::Errno;
    use std::path::Path;

    #[test]
    fn errno_mapping() {
        let p = Path::new("/dev/hidraw9");
        assert!(matches!(
            HalError::from_errno(Errno::EACCES, p),
            HalError::PermissionDenied { .. }
        ));
        assert!(matches!(
            HalError::from_errno(Errno::EPERM, p),
            HalError::PermissionDenied { .. }
        ));
        for e in [Errno::ENODEV, Errno::ENXIO, Errno::ESHUTDOWN] {
            assert!(matches!(HalError::from_errno(e, p), HalError::Disconnected));
        }
        assert!(matches!(
            HalError::from_errno(Errno::EPIPE, p),
            HalError::Io(e) if e.raw_os_error() == Some(Errno::EPIPE as i32)
        ));
        assert!(matches!(
            HalError::from_errno(Errno::EIO, p),
            HalError::Io(_)
        ));
        let msg = HalError::from_errno(Errno::EACCES, p).to_string();
        assert!(msg.contains("udev") && msg.contains("udevadm trigger"));
    }
}
