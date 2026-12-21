//! EXPERIMENTAL onboard-macro stream codec.
//!
//! The byte format is CONFIRMED by disassembly/emulation of the vendor routines
//! (findings section 13.1: writer 0x40afd0, reader 0x442fa0), but it has NOT yet been
//! verified against a real device read-back, so macro I/O stays behind the
//! experimental flag.
//!
//! * slot (data area of report 8, op 0x30 write / 0x31 read): `[index(1-based, 1..=20),
//!   count_hi, count_lo, events...]` followed by zero padding to 511 bytes. The count is
//!   a u16 BIG endian and is at most 168 (stream length `2 + 3*n <= 506`).
//! * event (3 bytes): `b0 = up<<7 | type<<4 | delay>>8 & 0xf`, `b1 = delay & 0xff`
//!   (forced to 1 when it would be 0, so delay 0 encodes as 1 and 256 as 257),
//!   `b2 = code`. Delay is in ms (12 bits, UI clamps to 1..=4095) and is the wait AFTER
//!   the event it is stored in (firmware semantics inferred from the vendor list builder).
//! * types: 1 = mouse button (mask 01 L, 02 R, 04 M, 08 Back, 10 Forward), 5 = keyboard
//!   (HID usage), 6 = modifier (mask 01 Ctrl, 02 Shift, 04 Alt, 08 Win; one bit per event,
//!   left/right not distinguished). The up bit is only used by types 1, 5 and 6.
//!   Types 2/3/4 (relative movement / wheel, signed byte) are decoded as `Unsupported`
//!   because the data model has no such event.
//! * The loop mode/count live in the matrix entry (`70 id mode count`), not here.
//!
//! Lossy cases (inherent to the vendor format): right-hand modifier usages (HID e4..e7)
//! are written as the shared modifier mask and read back as the left-hand usage (e0..e3);
//! a delay of 256 ms (or any multiple of 256) reads back as +1 ms; a delay of 0 or 1 ms
//! reads back as no delay at all.
//!
//! Writes are only possible when the experimental flag is enabled on the driver.

use super::info::{MAX_MACRO_EVENTS, MAX_MACROS};
use crate::HalError;
use tuxmouse_core::model::{Macro, MacroEvent, MouseButton};

/// Total data-area bytes used by a macro record (index + 510-byte stream).
pub const RECORD_LEN: usize = 511;
const TYPE_BUTTON: u8 = 1;
const TYPE_KEY: u8 = 5;
const TYPE_MODIFIER: u8 = 6;
const UP: u8 = 0x80;
const MAX_DELAY: u32 = 0x0fff;

fn invalid(msg: impl Into<String>) -> HalError {
    HalError::InvalidInput(msg.into())
}

fn mask(b: MouseButton) -> u8 {
    match b {
        MouseButton::Left => 0x01,
        MouseButton::Right => 0x02,
        MouseButton::Middle => 0x04,
        MouseButton::Back => 0x08,
        MouseButton::Forward => 0x10,
    }
}
fn button(m: u8) -> Option<MouseButton> {
    Some(match m {
        0x01 => MouseButton::Left,
        0x02 => MouseButton::Right,
        0x04 => MouseButton::Middle,
        0x08 => MouseButton::Back,
        0x10 => MouseButton::Forward,
        _ => return None,
    })
}

/// HID modifier usage (e0..e7) -> vendor modifier mask.
fn modifier_mask(usage: u8) -> Option<u8> {
    match usage {
        0xe0 | 0xe4 => Some(0x01),
        0xe1 | 0xe5 => Some(0x02),
        0xe2 | 0xe6 => Some(0x04),
        0xe3 | 0xe7 => Some(0x08),
        _ => None,
    }
}
/// Vendor modifier mask -> left-hand HID usage.
fn modifier_usage(m: u8) -> Option<u8> {
    match m {
        0x01 => Some(0xe0),
        0x02 => Some(0xe1),
        0x04 => Some(0xe2),
        0x08 => Some(0xe3),
        _ => None,
    }
}

/// Encode `m` into the 511-byte data payload for slot `index` (1-based).
/// A `Delay` is folded into the delay field of the *preceding* event (the delay is the
/// wait after that event); consecutive delays are summed. A macro may not start with a
/// delay.
pub fn encode_macro(index: u8, m: &Macro) -> Result<Vec<u8>, HalError> {
    if !(1..=MAX_MACROS as u8).contains(&index) {
        return Err(invalid(format!(
            "macro index {index} out of range 1..={MAX_MACROS}"
        )));
    }
    // (b0 without delay nibble, code, delay)
    let mut events: Vec<(u8, u8, u32)> = Vec::new();
    for ev in &m.events {
        let (b0, code) = match ev {
            MacroEvent::Delay(ms) => {
                let last = events
                    .last_mut()
                    .ok_or_else(|| invalid("a macro cannot start with a delay"))?;
                last.2 = last.2.saturating_add(*ms);
                if last.2 > MAX_DELAY {
                    return Err(invalid(format!("macro delay exceeds {MAX_DELAY} ms")));
                }
                continue;
            }
            MacroEvent::KeyDown(k) | MacroEvent::KeyUp(k) => {
                let up = if matches!(ev, MacroEvent::KeyUp(_)) {
                    UP
                } else {
                    0
                };
                match modifier_mask(*k) {
                    Some(mk) => (up | (TYPE_MODIFIER << 4), mk),
                    None if *k == 0 => return Err(invalid("macro key usage 0 is invalid")),
                    None => (up | (TYPE_KEY << 4), *k),
                }
            }
            MacroEvent::ButtonDown(b) => (TYPE_BUTTON << 4, mask(*b)),
            MacroEvent::ButtonUp(b) => (UP | (TYPE_BUTTON << 4), mask(*b)),
        };
        events.push((b0, code, 0));
    }
    if events.len() > MAX_MACRO_EVENTS {
        return Err(invalid(format!(
            "macro has {} events, maximum is {MAX_MACRO_EVENTS}",
            events.len()
        )));
    }
    let mut out = vec![0u8; RECORD_LEN];
    out[0] = index;
    out[1..3].copy_from_slice(&(events.len() as u16).to_be_bytes());
    for (i, (b0, code, delay)) in events.iter().enumerate() {
        let lo = (*delay & 0xff) as u8;
        let o = 3 + 3 * i;
        out[o] = b0 | ((delay >> 8) & 0x0f) as u8;
        out[o + 1] = if lo == 0 { 1 } else { lo };
        out[o + 2] = *code;
    }
    Ok(out)
}

/// Decode a macro record as returned by a 0x31 read (data area, >= 511 bytes).
pub fn decode_macro(name: &str, data: &[u8]) -> Result<Macro, HalError> {
    if data.len() < RECORD_LEN {
        return Err(HalError::Protocol(format!(
            "macro record too short: {} bytes",
            data.len()
        )));
    }
    let count = usize::from(u16::from_be_bytes([data[1], data[2]]));
    if count > MAX_MACRO_EVENTS {
        return Err(HalError::Protocol(format!(
            "macro event count {count} implausible"
        )));
    }
    let mut events = Vec::new();
    for i in 0..count {
        let e = &data[3 + 3 * i..6 + 3 * i];
        let up = e[0] & UP != 0;
        let ty = (e[0] >> 4) & 0x07;
        let delay = (u32::from(e[0] & 0x0f) << 8) | u32::from(e[1]);
        events.push(match ty {
            TYPE_KEY => {
                if up {
                    MacroEvent::KeyUp(e[2])
                } else {
                    MacroEvent::KeyDown(e[2])
                }
            }
            TYPE_MODIFIER => {
                let u = modifier_usage(e[2]).ok_or_else(|| {
                    HalError::Protocol(format!("invalid modifier mask 0x{:02x} in macro", e[2]))
                })?;
                if up {
                    MacroEvent::KeyUp(u)
                } else {
                    MacroEvent::KeyDown(u)
                }
            }
            TYPE_BUTTON => {
                let b = button(e[2]).ok_or_else(|| {
                    HalError::Protocol(format!("unknown mouse mask 0x{:02x} in macro", e[2]))
                })?;
                if up {
                    MacroEvent::ButtonUp(b)
                } else {
                    MacroEvent::ButtonDown(b)
                }
            }
            2..=4 => {
                return Err(HalError::Unsupported(format!(
                    "macro event type {ty} (mouse movement/wheel) is not representable"
                )));
            }
            _ => return Err(HalError::Protocol(format!("unknown macro event type {ty}"))),
        });
        if delay > 1 {
            events.push(MacroEvent::Delay(delay));
        }
    }
    Ok(Macro {
        name: name.to_owned(),
        events,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stream bytes (data[1..]) emulated from the vendor writer, findings 13.1, with the
    /// wheel events (type 4) removed: count 7, ending with F1.
    fn vendor_record(with_wheel: bool) -> Vec<u8> {
        let mut ev: Vec<[u8; 3]> = vec![
            [0x50, 0x32, 0x04], // A down, d50
            [0xd0, 0x01, 0x04], // A up, d0 -> b1 forced to 1
            [0x10, 0x01, 0x01], // LMB down, d0
            [0x93, 0xe8, 0x01], // LMB up, d1000
            [0x6f, 0xff, 0x01], // Ctrl down, d4095
            [0xe3, 0x88, 0x01], // Ctrl up, d5000 wrapped to 904
        ];
        if with_wheel {
            ev.push([0x40, 0x0a, 0x03]);
            ev.push([0x40, 0x0a, 0xfd]);
        }
        ev.push([0x51, 0x23, 0x3a]); // F1 down, d0x123
        let mut r = vec![0u8; RECORD_LEN];
        r[0] = 1;
        r[1..3].copy_from_slice(&(ev.len() as u16).to_be_bytes());
        for (i, e) in ev.iter().enumerate() {
            r[3 + 3 * i..6 + 3 * i].copy_from_slice(e);
        }
        r
    }

    fn vendor_macro() -> Macro {
        Macro {
            name: "v".into(),
            events: vec![
                MacroEvent::KeyDown(0x04),
                MacroEvent::Delay(50),
                MacroEvent::KeyUp(0x04),
                MacroEvent::ButtonDown(MouseButton::Left),
                MacroEvent::ButtonUp(MouseButton::Left),
                MacroEvent::Delay(1000),
                MacroEvent::KeyDown(0xe0),
                MacroEvent::Delay(4095),
                MacroEvent::KeyUp(0xe0),
                MacroEvent::Delay(904),
                MacroEvent::KeyDown(0x3a),
                MacroEvent::Delay(0x123),
            ],
        }
    }

    #[test]
    fn golden_vendor_bytes() {
        let m = vendor_macro();
        let enc = encode_macro(1, &m).unwrap();
        assert_eq!(enc, vendor_record(false));
        assert_eq!(decode_macro("v", &vendor_record(false)).unwrap(), m);
    }

    #[test]
    fn wheel_events_are_unsupported_on_decode() {
        assert!(matches!(
            decode_macro("v", &vendor_record(true)),
            Err(HalError::Unsupported(_))
        ));
    }

    #[test]
    fn delay_quirks() {
        let enc = |d| {
            let m = Macro {
                name: String::new(),
                events: vec![MacroEvent::KeyDown(4), MacroEvent::Delay(d)],
            };
            encode_macro(2, &m).unwrap()
        };
        // 256 -> nibble 1, b1 forced to 1 (257)
        assert_eq!(&enc(256)[3..6], &[0x51, 0x01, 0x04]);
        assert_eq!(&enc(512)[3..6], &[0x52, 0x01, 0x04]);
        // plain 0 -> b1 = 1
        let z = Macro {
            name: String::new(),
            events: vec![MacroEvent::KeyDown(4)],
        };
        assert_eq!(&encode_macro(2, &z).unwrap()[..6], &[2, 0, 1, 0x50, 1, 4]);
        assert!(
            decode_macro("", &enc(256))
                .unwrap()
                .events
                .contains(&MacroEvent::Delay(257))
        );
        // wrapping is not emulated: > 4095 is rejected
        let too_long = Macro {
            name: String::new(),
            events: vec![MacroEvent::KeyDown(4), MacroEvent::Delay(5000)],
        };
        assert!(encode_macro(1, &too_long).is_err());
    }

    #[test]
    fn modifiers_and_mouse_masks() {
        let m = Macro {
            name: String::new(),
            events: vec![
                MacroEvent::KeyDown(0xe5),
                MacroEvent::KeyUp(0xe5),
                MacroEvent::KeyDown(0xe3),
                MacroEvent::ButtonDown(MouseButton::Back),
                MacroEvent::ButtonUp(MouseButton::Forward),
            ],
        };
        let r = encode_macro(20, &m).unwrap();
        assert_eq!(r[0], 20);
        assert_eq!(&r[3..6], &[0x60, 1, 0x02]); // right shift -> shared shift mask, down
        assert_eq!(&r[6..9], &[0xe0, 1, 0x02]); // up
        assert_eq!(&r[9..12], &[0x60, 1, 0x08]);
        assert_eq!(&r[12..15], &[0x10, 1, 0x08]);
        assert_eq!(&r[15..18], &[0x90, 1, 0x10]);
        let back = decode_macro("", &r).unwrap();
        assert_eq!(back.events[0], MacroEvent::KeyDown(0xe1)); // left variant
    }

    #[test]
    fn roundtrip() {
        let m = Macro {
            name: "t".into(),
            events: vec![
                MacroEvent::KeyDown(4),
                MacroEvent::Delay(50),
                MacroEvent::KeyUp(4),
                MacroEvent::ButtonDown(MouseButton::Left),
                MacroEvent::Delay(300),
                MacroEvent::ButtonUp(MouseButton::Left),
            ],
        };
        let rec = encode_macro(3, &m).unwrap();
        assert_eq!(rec.len(), RECORD_LEN);
        assert_eq!(&rec[..6], &[3, 0, 4, 0x50, 0x32, 4]);
        assert_eq!(decode_macro("t", &rec).unwrap(), m);
    }

    #[test]
    fn limits() {
        let long = Macro {
            name: String::new(),
            events: vec![MacroEvent::KeyDown(4); MAX_MACRO_EVENTS + 1],
        };
        assert!(encode_macro(1, &long).is_err());
        assert!(encode_macro(0, &long).is_err());
        let full = Macro {
            name: String::new(),
            events: vec![MacroEvent::KeyDown(4); MAX_MACRO_EVENTS],
        };
        assert_eq!(&encode_macro(1, &full).unwrap()[1..3], &[0, 168]);
        let leading = Macro {
            name: String::new(),
            events: vec![MacroEvent::Delay(5), MacroEvent::KeyDown(4)],
        };
        assert!(encode_macro(1, &leading).is_err());
        assert!(
            encode_macro(
                1,
                &Macro {
                    name: String::new(),
                    events: vec![MacroEvent::KeyDown(0)]
                }
            )
            .is_err()
        );
    }
}
