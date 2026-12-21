//! Minimal HID report-descriptor parser: per (report id, kind) usage page and size.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReportKind {
    Input,
    Output,
    Feature,
}

/// One report as declared by a descriptor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportInfo {
    /// Report id (0 = descriptor uses no report ids).
    pub id: u8,
    pub kind: ReportKind,
    /// Usage page in effect at the first field of this report.
    pub usage_page: u16,
    /// Total length in bytes including the id byte when `id != 0`.
    pub len: usize,
}

/// Parse a raw report descriptor. Reports are sorted by (id, kind).
pub fn parse_report_descriptor(desc: &[u8]) -> Vec<ReportInfo> {
    let mut usage_page = 0u16;
    let mut size = 0u32;
    let mut count = 0u32;
    let mut id = 0u8;
    // (id, kind) -> (first usage page, bits)
    let mut map: BTreeMap<(u8, ReportKind), (u16, u64)> = BTreeMap::new();

    let mut i = 0;
    while i < desc.len() {
        let prefix = desc[i];
        if prefix == 0xFE {
            // Long item: next byte is data length.
            let n = desc.get(i + 1).copied().unwrap_or(0) as usize;
            i += 3 + n;
            continue;
        }
        let n = match prefix & 3 {
            3 => 4,
            k => k as usize,
        };
        let Some(data) = desc.get(i + 1..i + 1 + n) else {
            break;
        };
        let value = data.iter().rev().fold(0u32, |a, &b| (a << 8) | b as u32);
        i += 1 + n;
        let kind = match prefix & 0xFC {
            0x80 => Some(ReportKind::Input),
            0x90 => Some(ReportKind::Output),
            0xB0 => Some(ReportKind::Feature),
            _ => None,
        };
        match (prefix & 0x0C, prefix & 0xF0) {
            (0x04, 0x00) => usage_page = value as u16,
            (0x04, 0x70) => size = value,
            (0x04, 0x80) => id = value as u8,
            (0x04, 0x90) => count = value,
            _ => {}
        }
        if let Some(kind) = kind {
            let e = map.entry((id, kind)).or_insert((usage_page, 0));
            e.1 += u64::from(size) * u64::from(count);
        }
    }

    map.into_iter()
        .map(|((id, kind), (usage_page, bits))| ReportInfo {
            id,
            kind,
            usage_page,
            len: bits.div_ceil(8) as usize + usize::from(id != 0),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// Interface 0 of 258a:002f (plain mouse).
    const IF0: &str = "05010902a1010901a1000509190129051500250195057501810295017503810305010930093116008026ff7f75109502810609381581257f750895018106050c0a3802950175088106c0c0";
    /// Interface 1 of 258a:002f (keyboard, consumer, vendor reports).
    const IF1: &str = "05010906a1018501050719e029e71500250175019508810295067508150026ff00050719002aff008100c0060c000901a10185022501150075010ab5000ab6000ab7000acd000ae2000aa2000ae9000aea00950881030a83010a94010a86010a88010a8a010a92010aa8020a8401950881030a21020a23020a24020a25020a26020a27020a2a020ab10295088103c00600ff0901a1018508150026ff00190129027508960702b102c00600ff0901a1018507150026ff0019012902750895078100c00600ff0901a1018505150026ff001901290275089507b102c00601ff0901a1018506150026ff001901290275089507b102c0";

    fn find(r: &[ReportInfo], id: u8, kind: ReportKind) -> &ReportInfo {
        r.iter().find(|x| x.id == id && x.kind == kind).unwrap()
    }

    #[test]
    fn interface0_plain_mouse() {
        let r = parse_report_descriptor(&unhex(IF0));
        assert_eq!(r.len(), 1);
        assert_eq!(
            r[0],
            ReportInfo {
                id: 0,
                kind: ReportKind::Input,
                usage_page: 0x09,
                len: 7
            }
        );
    }

    #[test]
    fn interface1_vendor_reports() {
        let r = parse_report_descriptor(&unhex(IF1));
        let f8 = find(&r, 8, ReportKind::Feature);
        assert_eq!((f8.usage_page, f8.len), (0xFF00, 520));
        let i7 = find(&r, 7, ReportKind::Input);
        assert_eq!((i7.usage_page, i7.len), (0xFF00, 8));
        assert_eq!(find(&r, 5, ReportKind::Feature).usage_page, 0xFF00);
        assert_eq!(find(&r, 5, ReportKind::Feature).len, 8);
        let f6 = find(&r, 6, ReportKind::Feature);
        assert_eq!((f6.usage_page, f6.len), (0xFF01, 8));
        assert_eq!(find(&r, 1, ReportKind::Input).usage_page, 0x07);
        assert_eq!(find(&r, 2, ReportKind::Input).usage_page, 0x0C);
    }

    #[test]
    fn truncated_input_does_not_panic() {
        let d = unhex(IF1);
        for n in 0..d.len() {
            let _ = parse_report_descriptor(&d[..n]);
        }
    }
}
