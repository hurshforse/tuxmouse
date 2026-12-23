//! hidraw enumeration via udev.

use crate::HalError;
use crate::hid_descriptor::{ReportInfo, ReportKind, parse_report_descriptor};
use std::path::{Path, PathBuf};

/// Length (including report id) of the vendor feature report used by the
/// configuration interface.
pub const CONFIG_REPORT_LEN: usize = 520;

/// A VID/PID pair to match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SupportedId {
    pub vid: u16,
    pub pid: u16,
}

/// A discovered hidraw node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HidNodeInfo {
    pub devnode: PathBuf,
    pub vid: u16,
    pub pid: u16,
    /// USB interface number, if known.
    pub interface: Option<u8>,
    pub name: String,
    pub phys: String,
    pub report_ids: Vec<ReportInfo>,
}

/// Pick the "config interface": the node with a Feature report of 520 bytes.
pub fn pick_config_interface(nodes: &[HidNodeInfo]) -> Option<&HidNodeInfo> {
    nodes.iter().find(|n| {
        n.report_ids
            .iter()
            .any(|r| r.kind == ReportKind::Feature && r.len == CONFIG_REPORT_LEN)
    })
}

/// Read the report descriptor for a hidraw node from sysfs (no device I/O).
pub fn read_sysfs_descriptor(devnode: &Path) -> Result<Vec<u8>, HalError> {
    let name = devnode
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| HalError::InvalidInput(format!("bad devnode {}", devnode.display())))?;
    let p = Path::new("/sys/class/hidraw")
        .join(name)
        .join("device/report_descriptor");
    std::fs::read(&p).map_err(|e| HalError::from_io(e, &p))
}

/// Parse `HID_ID=0003:0000258A:0000002F` into (vid, pid).
pub(crate) fn parse_hid_id(s: &str) -> Option<(u16, u16)> {
    let mut it = s.split(':');
    let _bus = it.next()?;
    let vid = u32::from_str_radix(it.next()?, 16).ok()?;
    let pid = u32::from_str_radix(it.next()?, 16).ok()?;
    Some((u16::try_from(vid).ok()?, u16::try_from(pid).ok()?))
}

/// Build node info from a udev hidraw device. Returns `None` if it lacks the
/// expected hid parent / properties or does not match `filter`.
pub(crate) fn node_from_device(dev: &udev::Device, filter: &[SupportedId]) -> Option<HidNodeInfo> {
    let devnode = dev.devnode()?.to_owned();
    let hid = dev.parent_with_subsystem("hid").ok().flatten()?;
    let prop = |k: &str| {
        hid.property_value(k)
            .and_then(|v| v.to_str())
            .map(str::to_owned)
    };
    let (vid, pid) = parse_hid_id(&prop("HID_ID")?)?;
    // Checked first so other devices' report descriptors are never read.
    if !matches_filter(vid, pid, filter) {
        return None;
    }
    let interface = hid
        .parent_with_subsystem_devtype("usb", "usb_interface")
        .ok()
        .flatten()
        .and_then(|i| {
            i.attribute_value("bInterfaceNumber")
                .and_then(|v| v.to_str())
                .and_then(|s| u8::from_str_radix(s.trim(), 16).ok())
        });
    let report_ids = std::fs::read(hid.syspath().join("report_descriptor"))
        .map(|d| parse_report_descriptor(&d))
        .unwrap_or_default();
    Some(HidNodeInfo {
        devnode,
        vid,
        pid,
        interface,
        name: prop("HID_NAME").unwrap_or_default(),
        phys: prop("HID_PHYS").unwrap_or_default(),
        report_ids,
    })
}

/// Enumerate hidraw nodes matching `filter`, sorted by devnode path.
pub fn discover(filter: &[SupportedId]) -> Result<Vec<HidNodeInfo>, HalError> {
    let mut e = udev::Enumerator::new()?;
    e.match_subsystem("hidraw")?;
    let mut out: Vec<HidNodeInfo> = e
        .scan_devices()?
        .filter_map(|d| node_from_device(&d, filter))
        .collect();
    out.sort_by(|a, b| a.devnode.cmp(&b.devnode));
    Ok(out)
}

fn matches_filter(vid: u16, pid: u16, filter: &[SupportedId]) -> bool {
    filter.iter().any(|f| f.vid == vid && f.pid == pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(path: &str, iface: u8, reports: Vec<ReportInfo>) -> HidNodeInfo {
        HidNodeInfo {
            devnode: path.into(),
            vid: 0x258a,
            pid: 0x2f,
            interface: Some(iface),
            name: String::new(),
            phys: String::new(),
            report_ids: reports,
        }
    }

    fn rep(id: u8, kind: ReportKind, len: usize) -> ReportInfo {
        ReportInfo {
            id,
            kind,
            usage_page: 0xFF00,
            len,
        }
    }

    #[test]
    fn picks_config_interface() {
        let nodes = vec![
            node("/dev/hidraw4", 0, vec![rep(0, ReportKind::Input, 7)]),
            node(
                "/dev/hidraw5",
                1,
                vec![
                    rep(7, ReportKind::Input, 8),
                    rep(8, ReportKind::Feature, 520),
                ],
            ),
        ];
        assert_eq!(
            pick_config_interface(&nodes).unwrap().devnode,
            Path::new("/dev/hidraw5")
        );
        assert!(pick_config_interface(&nodes[..1]).is_none());
        // Input of the same length must not match.
        let n = vec![node("/dev/x", 1, vec![rep(8, ReportKind::Input, 520)])];
        assert!(pick_config_interface(&n).is_none());
    }

    #[test]
    fn hid_id_parse() {
        assert_eq!(parse_hid_id("0003:0000258A:0000002F"), Some((0x258a, 0x2f)));
        assert_eq!(parse_hid_id("garbage"), None);
    }

    #[test]
    #[ignore = "requires udev and real hardware"]
    fn discover_smoke() {
        let nodes = discover(&[SupportedId {
            vid: 0x258a,
            pid: 0x2f,
        }])
        .unwrap();
        println!("{nodes:#?}");
    }
}
