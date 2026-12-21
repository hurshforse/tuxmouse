//! `tuxmousectl probe`: strictly read-only protocol probe.
//!
//! Only opcodes proven to be pure queries (docs/PROTOCOL.md) can be sent, and the
//! allowlist is enforced here before any ioctl. Report 8 is never *set*, and
//! report 6 is never touched.

use std::path::Path;
use std::time::Duration;
use tuxmouse_hal::{HalError, HidrawTransport, Transport};

const CMD_REPORT: u8 = 0x05;
const DATA_REPORT: u8 = 0x08;
const DATA_LEN: usize = 520;
/// Delay the vendor app uses between SendCmd and GetFeature (0x40a259: Sleep(0x14)).
const CMD_DELAY: Duration = Duration::from_millis(20);

/// A read-only query: opcode + p1, and which report carries the answer.
#[derive(Clone, Copy)]
struct Query {
    name: &'static str,
    op: u8,
    p1: u8,
    reply: u8,
}

/// Returns true if `(pid, op, p1)` is an allowlisted pure read.
fn allowed(pid: u16, op: u8, p1: u8) -> bool {
    match (pid, op) {
        (_, 0x01) | (_, 0x80) | (_, 0x90) => p1 == 0,
        (0x002E, 0x11 | 0x12) => p1 == 0,
        (0x002F, 0x21 | 0x22) => p1 == 0,
        (_, 0x31) => (1..=20).contains(&p1),
        _ => false,
    }
}

fn queries(pid: u16, macros: bool) -> Vec<Query> {
    let mode = if pid == 0x002E { 0x10 } else { 0x20 };
    let mut q = vec![
        Query {
            name: "psd",
            op: 0x01,
            p1: 0,
            reply: CMD_REPORT,
        },
        Query {
            name: "battery",
            op: 0x90,
            p1: 0,
            reply: CMD_REPORT,
        },
        Query {
            name: "general",
            op: mode | 0x01,
            p1: 0,
            reply: DATA_REPORT,
        },
        Query {
            name: "matrix",
            op: mode | 0x02,
            p1: 0,
            reply: DATA_REPORT,
        },
        Query {
            name: "online",
            op: 0x80,
            p1: 0,
            reply: CMD_REPORT,
        },
    ];
    if macros {
        for i in 1..=20u8 {
            q.push(Query {
                name: "macro",
                op: 0x31,
                p1: i,
                reply: DATA_REPORT,
            });
        }
    }
    q
}

fn hex(b: &[u8]) -> String {
    b.iter()
        .map(|x| format!("{x:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn with_retry<T>(mut f: impl FnMut() -> Result<T, HalError>) -> Result<T, HalError> {
    let mut last = None;
    for _ in 0..3 {
        match f() {
            Ok(v) => return Ok(v),
            Err(e @ HalError::PermissionDenied { .. }) => return Err(e),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(Duration::from_millis(200));
            }
        }
    }
    Err(last.expect("at least one attempt"))
}

pub fn probe(devnode: &Path, macros: bool, out_dir: Option<&Path>) -> Result<(), HalError> {
    let mut t = HidrawTransport::open(devnode)?;
    let (_bus, vid, pid) = t.raw_info()?;
    if vid != 0x258A || !(pid == 0x002E || pid == 0x002F) {
        return Err(HalError::Unsupported(format!(
            "{vid:04x}:{pid:04x} is not an M811"
        )));
    }
    println!(
        "probing {} ({vid:04x}:{pid:04x}) read-only",
        devnode.display()
    );
    if let Some(d) = out_dir {
        std::fs::create_dir_all(d)?;
    }
    for q in queries(pid, macros) {
        assert!(allowed(pid, q.op, q.p1), "probe query not on allowlist");
        let cmd = [CMD_REPORT, q.op, q.p1, 0, 0, 0, 0, 0];
        let reply = with_retry(|| {
            t.set_feature(&cmd)?;
            std::thread::sleep(CMD_DELAY);
            let mut buf = vec![0u8; if q.reply == DATA_REPORT { DATA_LEN } else { 8 }];
            buf[0] = q.reply;
            let n = t.get_feature(&mut buf)?;
            buf.truncate(n);
            Ok(buf)
        })?;
        let label = if q.name == "macro" {
            format!("macro{:02}", q.p1)
        } else {
            q.name.to_string()
        };
        if reply.len() > 8 {
            // Skip all-zero macro slots to keep output short.
            if q.name == "macro" && reply[8..].iter().all(|&b| b == 0 || b == 0xff) {
                println!("{label:<9} op {:02x}: empty", q.op);
            } else {
                println!("{label:<9} op {:02x}: header {}", q.op, hex(&reply[..8]));
                for (i, chunk) in reply[8..].chunks(16).enumerate() {
                    if chunk.iter().any(|&b| b != 0) {
                        println!("    {:03x}: {}", i * 16, hex(chunk));
                    }
                }
            }
        } else {
            println!("{label:<9} op {:02x}: {}", q.op, hex(&reply));
        }
        if let Some(d) = out_dir {
            let file = d.join(format!("m811_{pid:04x}_{label}.hex"));
            std::fs::write(&file, hex(&reply) + "\n")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_blocks_writes_and_unknown_opcodes() {
        for op in [0x30u8, 0x40, 0x41, 0x50, 0xa0, 0xf0, 0xff, 0x00] {
            assert!(!allowed(0x002F, op, 0), "{op:#x}");
            assert!(!allowed(0x002E, op, 1), "{op:#x}");
        }
        // Mode-specific opcodes only for their own PID.
        assert!(!allowed(0x002F, 0x11, 0));
        assert!(!allowed(0x002E, 0x21, 0));
        // 0x31 only as a macro-slot read.
        assert!(!allowed(0x002F, 0x31, 0));
        assert!(allowed(0x002F, 0x31, 20));
        assert!(!allowed(0x002F, 0x31, 21));
    }

    #[test]
    fn every_generated_query_is_allowed() {
        for pid in [0x002E, 0x002F] {
            for q in queries(pid, true) {
                assert!(allowed(pid, q.op, q.p1), "{} {:#x}", q.name, q.op);
            }
        }
    }
}
