//! Pure wire-format codec for the M811 general block and button matrix.
//! No I/O. See docs/re/PROTOCOL_FINDINGS.md sections 4 and 5.
//!
//! Encoders never build a block from scratch: they patch a copy of the block
//! read from the device and touch only the bytes of fields that actually
//! changed (decoded value differs from the decoded value of the raw block).
//! The only unconditional writes are the vendor app's write-time markers.

use super::info::{
    BUTTON_COUNT, M811, MAX_MACROS, STEADY_MAGENTA_WIRE_INDEX, STEADY_PALETTE, STEADY_PALETTE_NAMES,
};
use crate::HalError;
use std::collections::BTreeMap;
use tuxmouse_core::keys::{media_from_linux_usage, media_linux_usage};
use tuxmouse_core::model::{
    ButtonAction, DpiSettings, DpiStage, EffectParams, Lighting, LightingEffect, MacroRepeat,
    MediaKey, Modifiers, MouseButton, PollingRate, Rgb, SpecialFunction,
};

/// Bytes of the general block that are meaningful (length field 0x0092).
pub const GENERAL_LEN: usize = 146;
/// Bytes of the matrix (20 x u32; length field 0x0050).
pub const MATRIX_LEN: usize = 80;
/// Matrix write on the dongle also carries this marker at data[80].
pub const MATRIX_MARKER_OFFSET: usize = 80;
pub const MATRIX_MARKER: u8 = 0xA5;

pub const OFF_HEAD_MARKER: usize = 0;
pub const HEAD_MARKER: u8 = 0x64;
pub const OFF_TAIL_MARKER: usize = 0x90;
pub const TAIL_MARKER: u8 = 0xA5;
/// Bytes the vendor app overwrites with fixed values on every general write.
pub const GENERAL_MARKER_OFFSETS: [usize; 2] = [OFF_HEAD_MARKER, OFF_TAIL_MARKER];

const OFF_SENSOR: usize = 1;
const OFF_RATE: usize = 2;
const OFF_STAGES: usize = 3;
const OFF_X: usize = 5;
const OFF_Y: usize = 21;
const OFF_COLORS: usize = 37;
pub const OFF_MODE: usize = 0x3d;
const MAX_STAGES: usize = 8;
const SENSOR_PAW3395: u8 = 0x17;
const MAX_DPI_CODE: u16 = 519; // 26000 / 50 - 1

fn invalid(msg: impl Into<String>) -> HalError {
    HalError::InvalidInput(msg.into())
}
fn proto(msg: impl Into<String>) -> HalError {
    HalError::Protocol(msg.into())
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

/// Sanity check of a general block read from the device (vendor app checks the
/// same things: known sensor, non-zero stage byte; we additionally check ranges).
pub fn validate_general(raw: &[u8]) -> Result<(), HalError> {
    if raw.len() < GENERAL_LEN {
        return Err(proto(format!(
            "general block too short: {} bytes",
            raw.len()
        )));
    }
    if raw[OFF_SENSOR] & 0x3f != SENSOR_PAW3395 {
        return Err(proto(format!(
            "unexpected sensor code 0x{:02x}",
            raw[OFF_SENSOR] & 0x3f
        )));
    }
    let rate = raw[OFF_RATE] & 0x0f;
    if !(1..=4).contains(&rate) {
        return Err(proto(format!("unexpected polling rate code {rate}")));
    }
    let count = (raw[OFF_STAGES] & 0x0f) as usize;
    let cur = (raw[OFF_STAGES] >> 4) as usize;
    if !(1..=MAX_STAGES).contains(&count) || cur < 1 || cur > count {
        return Err(proto(format!(
            "implausible DPI stage byte 0x{:02x}",
            raw[OFF_STAGES]
        )));
    }
    for i in 0..count {
        if x_code(raw, i) > MAX_DPI_CODE {
            return Err(proto(format!(
                "DPI code {} out of range for stage {}",
                x_code(raw, i),
                i + 1
            )));
        }
    }
    Ok(())
}

/// Compare two general blocks ignoring the marker bytes and treating LED mode
/// 0 and 10 (both "off") as equal.
pub fn general_equivalent(a: &[u8], b: &[u8]) -> bool {
    if a.len() < GENERAL_LEN || b.len() < GENERAL_LEN {
        return false;
    }
    (0..GENERAL_LEN).all(|i| {
        if GENERAL_MARKER_OFFSETS.contains(&i) {
            true
        } else if i == OFF_MODE {
            effect_from_mode(a[i]) == effect_from_mode(b[i])
        } else {
            a[i] == b[i]
        }
    })
}

// ---------------------------------------------------------------------------
// General block: decode
// ---------------------------------------------------------------------------

fn x_code(raw: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([raw[OFF_X + 2 * i], raw[OFF_X + 2 * i + 1]])
}
fn y_code(raw: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([raw[OFF_Y + 2 * i], raw[OFF_Y + 2 * i + 1]])
}
fn code_to_dpi(code: u16) -> u32 {
    (u32::from(code) + 1) * 50
}
/// DPI -> wire code. Caller must have validated the range.
fn dpi_to_code(dpi: u32) -> u16 {
    (dpi / 50 - 1) as u16
}

pub fn polling_from_code(code: u8) -> Option<PollingRate> {
    match code {
        1 => Some(PollingRate::Hz125),
        2 => Some(PollingRate::Hz250),
        3 => Some(PollingRate::Hz500),
        4 => Some(PollingRate::Hz1000),
        _ => None,
    }
}
pub fn polling_to_code(rate: PollingRate) -> u8 {
    match rate {
        PollingRate::Hz125 => 1,
        PollingRate::Hz250 => 2,
        PollingRate::Hz500 => 3,
        PollingRate::Hz1000 => 4,
    }
}

pub fn effect_from_mode(mode: u8) -> LightingEffect {
    match mode {
        1..=9 => LightingEffect::ALL[usize::from(mode) - 1],
        // 0 = off per findings; 10 = the "LED OFF" slot; anything else is unknown
        // and treated as off for display (the encoder leaves such a byte alone
        // unless the user picks a different effect).
        _ => LightingEffect::Off,
    }
}
pub fn mode_from_effect(e: LightingEffect) -> u8 {
    match e {
        LightingEffect::Off => 0,
        other => LightingEffect::ALL
            .iter()
            .position(|x| *x == other)
            .map_or(0, |i| i as u8 + 1),
    }
}

fn rgb_at(raw: &[u8], off: usize) -> Rgb {
    Rgb::new(raw[off], raw[off + 1], raw[off + 2])
}
fn put_rgb(raw: &mut [u8], off: usize, c: Rgb) {
    raw[off] = c.r;
    raw[off + 1] = c.g;
    raw[off + 2] = c.b;
}

/// Active DPI stage (0-based index into the enabled stages) from a general block, decoding
/// only the stage byte (high nibble = 1-based position, low nibble = enabled count).
pub fn decode_active_stage(raw: &[u8]) -> Result<usize, HalError> {
    let b = *raw
        .get(OFF_STAGES)
        .ok_or_else(|| proto("general block too short for the stage byte"))?;
    let (count, cur) = ((b & 0x0f) as usize, (b >> 4) as usize);
    if !(1..=MAX_STAGES).contains(&count) || cur < 1 || cur > count {
        return Err(proto(format!("implausible DPI stage byte 0x{b:02x}")));
    }
    Ok(cur - 1)
}

/// Decode (polling rate, DPI settings, lighting) from a general block.
pub fn decode_general(raw: &[u8]) -> Result<(PollingRate, DpiSettings, Lighting), HalError> {
    validate_general(raw)?;
    let rate = polling_from_code(raw[OFF_RATE] & 0x0f).ok_or_else(|| proto("bad polling code"))?;
    Ok((rate, decode_dpi(raw), decode_lighting(raw)))
}

fn decode_dpi(raw: &[u8]) -> DpiSettings {
    let count = (raw[OFF_STAGES] & 0x0f) as usize;
    let cur = (raw[OFF_STAGES] >> 4) as usize;
    let xy = raw[OFF_RATE] & 0x80 != 0;
    let stages = (0..count)
        .map(|i| {
            let x = code_to_dpi(x_code(raw, i));
            let y = if xy { code_to_dpi(y_code(raw, i)) } else { x };
            DpiStage {
                x,
                y,
                color: rgb_at(raw, OFF_COLORS + 3 * i),
            }
        })
        .collect();
    DpiSettings {
        stages,
        current: cur - 1,
        xy_independent: xy,
    }
}

fn decode_lighting(raw: &[u8]) -> Lighting {
    // Only effects the model offers carry parameters (modes 4/8/9 render nothing on this
    // firmware; a device that reports one still decodes as the active effect).
    let params: BTreeMap<_, _> = LightingEffect::ALL
        .iter()
        .filter(|e| M811.effect_caps(**e).is_some())
        .map(|e| (*e, decode_params(raw, *e)))
        .collect();
    Lighting {
        effect: effect_from_mode(raw[OFF_MODE]),
        params,
    }
}

/// Colour shown for a Steady preset index. Index 7 was observed to render magenta; other
/// out-of-range indices have unknown meaning and display as the first preset (they are
/// preserved on the wire unless the user picks a colour).
fn steady_color(idx: u8) -> Rgb {
    let pal = &STEADY_PALETTE;
    match usize::from(idx) {
        i if i < pal.len() => pal[i],
        7 => pal[6],
        _ => pal[0],
    }
}

fn steady_index(c: Rgb) -> Result<u8, HalError> {
    STEADY_PALETTE
        .iter()
        .position(|p| *p == c)
        .map(|i| {
            // Magenta is palette entry 6 but is written as the hardware-verified index 7.
            if i == 6 {
                STEADY_MAGENTA_WIRE_INDEX
            } else {
                i as u8
            }
        })
        .ok_or_else(|| {
            invalid(format!(
                "Steady colour {} is not a preset; the mouse only supports: {}",
                c.to_hex(),
                STEADY_PALETTE
                    .iter()
                    .zip(STEADY_PALETTE_NAMES)
                    .map(|(c, n)| format!("{n} ({})", c.to_hex()))
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        })
}

fn nib(b: u8) -> (u8, u8) {
    (b >> 4, b & 0x0f)
}

fn decode_params(raw: &[u8], e: LightingEffect) -> EffectParams {
    use LightingEffect::*;
    let mut p = EffectParams::default();
    match e {
        ColorfulStreaming => {
            let (b, s) = nib(raw[0x3e]);
            p.brightness = b;
            p.speed = s;
            p.reverse = raw[0x3f] == 1;
        }
        Steady => {
            p.brightness = raw[0x40] >> 4;
            p.colors = vec![steady_color(raw[0x40] & 0x0f)];
        }
        Breathing => {
            let (b, s) = nib(raw[0x44]);
            p.brightness = b;
            p.speed = s;
            let n = usize::from(raw[0x45]).min(7);
            p.colors = (0..n).map(|i| rgb_at(raw, 0x46 + 3 * i)).collect();
        }
        ColorfulTail => p.speed = raw[0x5b] & 0x0f,
        Neon => p.speed = raw[0x5c] & 0x0f,
        ColorfulSteady => p.colors = (0..5).map(|i| rgb_at(raw, 0x5e + 3 * i)).collect(),
        Flicker => p.colors = (0..2).map(|i| rgb_at(raw, 0x7d + 3 * i)).collect(),
        StarsTwinkle => p.speed = raw[0x83] & 0x0f,
        Wave => p.speed = raw[0x84] & 0x0f,
        Off => {}
    }
    p
}

// ---------------------------------------------------------------------------
// General block: encode
// ---------------------------------------------------------------------------

/// Produce the 146-byte block to write: a copy of `raw` with the changed
/// fields patched and the vendor write markers applied.
pub fn encode_general(
    raw: &[u8],
    rate: PollingRate,
    dpi: &DpiSettings,
    lighting: &Lighting,
) -> Result<Vec<u8>, HalError> {
    validate_general(raw)?;
    let mut out = raw[..GENERAL_LEN].to_vec();

    if polling_from_code(raw[OFF_RATE] & 0x0f) != Some(rate) {
        out[OFF_RATE] = (out[OFF_RATE] & 0xf0) | polling_to_code(rate);
    }

    // An unchanged table is never re-validated or rewritten (a device block with an
    // out-of-range Y code must not block button-only edits).
    let cur_dpi = decode_dpi(raw);
    if normalized(&cur_dpi) != normalized(dpi) {
        validate_dpi(dpi)?;
        patch_dpi(&mut out, dpi);
    }

    patch_lighting(&mut out, &decode_lighting(raw), lighting)?;

    out[OFF_HEAD_MARKER] = HEAD_MARKER;
    out[OFF_TAIL_MARKER] = TAIL_MARKER;
    Ok(out)
}

fn normalized(d: &DpiSettings) -> DpiSettings {
    let mut n = d.clone();
    if !n.xy_independent {
        for s in &mut n.stages {
            s.y = s.x;
        }
    }
    n
}

fn validate_dpi(d: &DpiSettings) -> Result<(), HalError> {
    let lim = &M811.dpi;
    if d.stages.is_empty() || d.stages.len() > lim.max_stages {
        return Err(invalid(format!(
            "DPI stage count must be 1..={}, got {}",
            lim.max_stages,
            d.stages.len()
        )));
    }
    if d.current >= d.stages.len() {
        return Err(invalid(format!(
            "current stage {} out of range (0..{})",
            d.current,
            d.stages.len()
        )));
    }
    for (i, s) in d.stages.iter().enumerate() {
        if !lim.is_valid(s.x) {
            return Err(invalid(format!(
                "stage {}: X DPI {} not a multiple of {} in {}..={}",
                i + 1,
                s.x,
                lim.step,
                lim.min,
                lim.max
            )));
        }
        if d.xy_independent && !lim.is_valid(s.y) {
            return Err(invalid(format!(
                "stage {}: Y DPI {} not a multiple of {} in {}..={}",
                i + 1,
                s.y,
                lim.step,
                lim.min,
                lim.max
            )));
        }
    }
    Ok(())
}

fn patch_dpi(out: &mut [u8], d: &DpiSettings) {
    let n = d.stages.len();
    out[OFF_RATE] = (out[OFF_RATE] & 0x7f) | if d.xy_independent { 0x80 } else { 0 };
    out[OFF_STAGES] = (((d.current + 1) as u8) << 4) | n as u8;
    for i in 0..MAX_STAGES {
        let code = d.stages.get(i).map_or(0, |s| dpi_to_code(s.x));
        out[OFF_X + 2 * i..OFF_X + 2 * i + 2].copy_from_slice(&code.to_le_bytes());
        if d.xy_independent {
            let ycode = d.stages.get(i).map_or(0, |s| dpi_to_code(s.y));
            out[OFF_Y + 2 * i..OFF_Y + 2 * i + 2].copy_from_slice(&ycode.to_le_bytes());
        }
    }
    // Colours of stages beyond `n` are preserved.
    for (i, s) in d.stages.iter().enumerate() {
        put_rgb(out, OFF_COLORS + 3 * i, s.color);
    }
}

fn patch_lighting(out: &mut [u8], cur: &Lighting, new: &Lighting) -> Result<(), HalError> {
    for (effect, params) in &new.params {
        let existing = cur.params.get(effect);
        if existing == Some(params) {
            continue;
        }
        patch_params(out, *effect, params)?;
    }
    if new.effect != cur.effect {
        if M811.effect_caps(new.effect).is_none() {
            return Err(HalError::Unsupported(format!(
                "lighting effect {} renders nothing on this firmware (hardware-verified) and cannot be selected",
                new.effect.label()
            )));
        }
        out[OFF_MODE] = mode_from_effect(new.effect);
    }
    Ok(())
}

fn check_nibble(what: &str, v: u8, max: u8) -> Result<(), HalError> {
    if v > max {
        Err(invalid(format!("{what} {v} exceeds maximum {max}")))
    } else {
        Ok(())
    }
}

fn patch_params(out: &mut [u8], e: LightingEffect, p: &EffectParams) -> Result<(), HalError> {
    use LightingEffect::*;
    let caps = M811
        .effect_caps(e)
        .ok_or_else(|| invalid(format!("effect {} not supported", e.label())))?;
    let lim = &M811.lighting;
    if !caps.speed && p.speed != 0 {
        return Err(invalid(format!("{} has no speed setting", e.label())));
    }
    if !caps.brightness && p.brightness != 0 {
        return Err(invalid(format!("{} has no brightness setting", e.label())));
    }
    if !caps.direction && p.reverse {
        return Err(invalid(format!("{} has no direction setting", e.label())));
    }
    if caps.speed {
        check_nibble("speed", p.speed, lim.max_speed)?;
    }
    if caps.brightness {
        check_nibble("brightness", p.brightness, lim.max_brightness)?;
    }
    let ncol = p.colors.len();
    let col_ok = match e {
        Breathing => (1..=caps.colors).contains(&ncol),
        _ => ncol == caps.colors,
    };
    if !col_ok {
        return Err(invalid(format!(
            "{}: unsupported colour count {} (model allows {})",
            e.label(),
            ncol,
            caps.colors
        )));
    }
    match e {
        ColorfulStreaming => {
            out[0x3e] = (p.brightness << 4) | p.speed;
            out[0x3f] = u8::from(p.reverse);
        }
        Steady => {
            // Byte 0x40: high nibble brightness, low nibble preset colour index.
            // Bytes 0x41..0x43 are ignored by the firmware and never written. An unchanged
            // colour keeps the stored nibble (it may be an index we cannot produce).
            out[0x40] = (out[0x40] & 0x0f) | (p.brightness << 4);
            if p.colors[0] != steady_color(out[0x40] & 0x0f) {
                out[0x40] = (out[0x40] & 0xf0) | steady_index(p.colors[0])?;
            }
        }
        Breathing => {
            out[0x44] = (p.brightness << 4) | p.speed;
            out[0x45] = ncol as u8;
            for (i, c) in p.colors.iter().enumerate() {
                put_rgb(out, 0x46 + 3 * i, *c);
            }
        }
        ColorfulTail => out[0x5b] = (out[0x5b] & 0xf0) | p.speed,
        Neon => out[0x5c] = (out[0x5c] & 0xf0) | p.speed,
        ColorfulSteady => {
            for (i, c) in p.colors.iter().enumerate() {
                put_rgb(out, 0x5e + 3 * i, *c);
            }
        }
        Flicker => {
            for (i, c) in p.colors.iter().enumerate() {
                put_rgb(out, 0x7d + 3 * i, *c);
            }
        }
        StarsTwinkle => out[0x83] = (out[0x83] & 0xf0) | p.speed,
        Wave => out[0x84] = (out[0x84] & 0xf0) | p.speed,
        Off => {}
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Button matrix
// ---------------------------------------------------------------------------

/// Factory default of the top rear button (meaning unresolved), always allowed as `Raw`.
const FACTORY_RAW_DEFAULT: [u8; 4] = [0x50, 0x06, 0, 0];

/// Special-function sub-codes under 0x50, CONFIRMED by vendor-app disassembly
/// (findings 13.2): `50 02` RGB on/off (handled separately as `LightingToggle`),
/// `50 04` "Polling rate switch", `50 07` "RGB Switch" (lighting effect cycle).
/// Deliberately NOT listed: `50 06` ("Switch mode", the factory default of the top rear
/// button) and `50 08`/`50 03`/`50 05` (no matching `SpecialFunction`); they stay `Raw`.
/// `(SpecialFunction, b1)`. Entries here are encoded AND decoded.
pub const SPECIAL_0X50_TABLE: &[(SpecialFunction, u8)] = &[
    (SpecialFunction::PollingRateCycle, 0x04),
    (SpecialFunction::LightingCycle, 0x07),
];

/// Consumer-control bitmap codes (`22 b1 b2 b3`, one bit per key), CONFIRMED by vendor
/// app disassembly (findings 13.3). Entries are encoded AND decoded.
pub const MEDIA_TABLE: &[(MediaKey, [u8; 3])] = &[
    (MediaKey::Next, [0x01, 0, 0]),
    (MediaKey::Previous, [0x02, 0, 0]),
    (MediaKey::Stop, [0x04, 0, 0]),
    (MediaKey::PlayPause, [0x08, 0, 0]),
    (MediaKey::Mute, [0x10, 0, 0]),
    (MediaKey::VolumeUp, [0x40, 0, 0]),
    (MediaKey::VolumeDown, [0x80, 0, 0]),
    (MediaKey::MediaPlayer, [0, 0x01, 0]),
    (MediaKey::MyComputer, [0, 0x02, 0]),
    (MediaKey::Email, [0, 0x10, 0]),
    (MediaKey::Calculator, [0, 0x20, 0]),
    (MediaKey::WebSearch, [0, 0, 0x01]),
    (MediaKey::WebHome, [0, 0, 0x02]),
    (MediaKey::WebBack, [0, 0, 0x04]),
    (MediaKey::WebForward, [0, 0, 0x08]),
    (MediaKey::WebStop, [0, 0, 0x10]),
    (MediaKey::WebRefresh, [0, 0, 0x20]),
    (MediaKey::WebFavorites, [0, 0, 0x40]),
];

fn mask_from_button(b: MouseButton) -> u8 {
    match b {
        MouseButton::Left => 0x01,
        MouseButton::Right => 0x02,
        MouseButton::Middle => 0x04,
        MouseButton::Back => 0x08,
        MouseButton::Forward => 0x10,
    }
}
fn button_from_mask(m: u8) -> Option<MouseButton> {
    match m {
        0x01 => Some(MouseButton::Left),
        0x02 => Some(MouseButton::Right),
        0x04 => Some(MouseButton::Middle),
        0x08 => Some(MouseButton::Back),
        0x10 => Some(MouseButton::Forward),
        _ => None,
    }
}
/// 0x31 multi-click only documents masks for L/R/M.
fn click_mask(b: MouseButton) -> Result<u8, HalError> {
    match b {
        MouseButton::Left | MouseButton::Right | MouseButton::Middle => Ok(mask_from_button(b)),
        _ => Err(HalError::Unsupported(
            "multi-click is only documented for left/right/middle buttons".into(),
        )),
    }
}

/// Decode one 4-byte hardware code. Never fails: unknown codes become `Raw`.
pub fn decode_action(code: [u8; 4]) -> ButtonAction {
    let [b0, b1, b2, b3] = code;
    let tail_zero = b2 == 0 && b3 == 0;
    let raw = ButtonAction::Raw(code);
    match b0 {
        0x11 if tail_zero => button_from_mask(b1).map_or(raw, ButtonAction::Mouse),
        0x12 if tail_zero => match b1 {
            0x01 => ButtonAction::ScrollUp,
            0xff => ButtonAction::ScrollDown,
            _ => raw,
        },
        // Keyboard-path media keys (`21 00 <usage> 00`), see `media_linux_usage`.
        0x21 if b1 == 0 && b3 == 0 && media_from_linux_usage(b2).is_some() => {
            ButtonAction::Media(media_from_linux_usage(b2).expect("checked"))
        }
        0x21 => ButtonAction::Key {
            modifiers: Modifiers(b1),
            keys: [b2, b3],
        },
        // Vendor consumer-bitmap encoding. Linux ignores it (hardware-verified), so a key
        // that also has a working keyboard-path form stays `Raw`: it is preserved as is,
        // but picking `Media(k)` for it is a real change that re-encodes as `21 00 <u> 00`.
        // Keys without a keyboard usage (Email, ...) only exist in this form.
        0x22 => MEDIA_TABLE
            .iter()
            .find(|(_, c)| *c == [b1, b2, b3])
            .filter(|(k, _)| media_linux_usage(*k).is_none())
            .map_or(raw, |(k, _)| ButtonAction::Media(*k)),
        0x31 => match (b1, b3) {
            (1 | 2 | 4, n) if n >= 1 => ButtonAction::MultiClick {
                button: button_from_mask(b1).unwrap_or(MouseButton::Left),
                count: n,
                interval_ms: b2,
            },
            _ => raw,
        },
        0x32 if b1 != 0 => ButtonAction::FireKey {
            key: b1,
            interval_ms: b2,
            count: b3,
        },
        0x41 if tail_zero => match b1 {
            0 => ButtonAction::Special(SpecialFunction::DpiCycle),
            1 => ButtonAction::Special(SpecialFunction::DpiUp),
            2 => ButtonAction::Special(SpecialFunction::DpiDown),
            _ => raw,
        },
        0x42 if tail_zero => {
            ButtonAction::Special(SpecialFunction::DpiLock((u32::from(b1) + 1) * 50))
        }
        0x50 if tail_zero => match b1 {
            0x02 => ButtonAction::Special(SpecialFunction::LightingToggle),
            0x00 | 0x01 => ButtonAction::Disabled,
            other => SPECIAL_0X50_TABLE
                .iter()
                .find(|(_, c)| *c == other)
                .map_or(raw, |(f, _)| ButtonAction::Special(*f)),
        },
        0x70 if (1..=MAX_MACROS as u8).contains(&b1) => {
            let repeat = match (b2, b3) {
                (1, n) if n >= 1 => Some(MacroRepeat::Times(n)),
                (2, _) => Some(MacroRepeat::WhileHeld),
                (4, _) => Some(MacroRepeat::UntilAnyPress),
                _ => None,
            };
            repeat.map_or(raw, |repeat| ButtonAction::Macro {
                slot: b1 - 1,
                repeat,
            })
        }
        _ => raw,
    }
}

/// Encode an action to its 4-byte hardware code.
pub fn encode_action(a: &ButtonAction) -> Result<[u8; 4], HalError> {
    Ok(match a {
        ButtonAction::Mouse(b) => [0x11, mask_from_button(*b), 0, 0],
        ButtonAction::ScrollUp => [0x12, 0x01, 0, 0],
        ButtonAction::ScrollDown => [0x12, 0xff, 0, 0],
        ButtonAction::Key { modifiers, keys } => [0x21, modifiers.0, keys[0], keys[1]],
        ButtonAction::MultiClick {
            button,
            count,
            interval_ms,
        } => {
            if *count == 0 {
                return Err(invalid("multi-click count must be at least 1"));
            }
            [0x31, click_mask(*button)?, *interval_ms, *count]
        }
        ButtonAction::FireButton { .. } => {
            return Err(HalError::Unsupported(
                "fire button shares opcode 0x31 with multi-click and its exact layout is unresolved".into(),
            ));
        }
        ButtonAction::FireKey {
            key,
            count,
            interval_ms,
        } => {
            if *key == 0 {
                return Err(invalid("fire key needs a HID usage"));
            }
            [0x32, *key, *interval_ms, *count]
        }
        ButtonAction::Media(k) => {
            // Linux-working keyboard path first; keys without a usage fall back to the
            // vendor consumer bitmap (Windows only).
            if let Some(u) = media_linux_usage(*k) {
                return Ok([0x21, 0, u, 0]);
            }
            let c = MEDIA_TABLE
                .iter()
                .find(|(m, _)| m == k)
                .map(|(_, c)| *c)
                .ok_or_else(|| HalError::Unsupported(format!("media key {k:?}")))?;
            [0x22, c[0], c[1], c[2]]
        }
        ButtonAction::Special(f) => match f {
            SpecialFunction::DpiCycle => [0x41, 0, 0, 0],
            SpecialFunction::DpiUp => [0x41, 1, 0, 0],
            SpecialFunction::DpiDown => [0x41, 2, 0, 0],
            SpecialFunction::DpiLock(dpi) => {
                if !M811.dpi.is_valid(*dpi) {
                    return Err(invalid(format!("DPI lock value {dpi} invalid")));
                }
                let code = dpi_to_code(*dpi);
                if code > 0xff {
                    return Err(HalError::Unsupported(
                        "DPI lock above 12800 DPI: the high byte of the lock code is not confirmed"
                            .into(),
                    ));
                }
                [0x42, code as u8, 0, 0]
            }
            SpecialFunction::LightingToggle => [0x50, 0x02, 0, 0],
            other => match SPECIAL_0X50_TABLE.iter().find(|(f, _)| f == other) {
                Some((_, c)) => [0x50, *c, 0, 0],
                None => {
                    return Err(HalError::Unsupported(format!(
                        "{other:?}: 0x50 sub-code not yet identified"
                    )));
                }
            },
        },
        ButtonAction::Macro { slot, repeat } => {
            if usize::from(*slot) >= MAX_MACROS {
                return Err(invalid(format!(
                    "macro slot {slot} out of range (0..{MAX_MACROS})"
                )));
            }
            let (mode, count) = match repeat {
                MacroRepeat::Times(0) => {
                    return Err(invalid("macro repeat count must be at least 1"));
                }
                MacroRepeat::Times(n) => (1, *n),
                MacroRepeat::WhileHeld => (2, 1),
                MacroRepeat::UntilAnyPress => (4, 1),
            };
            [0x70, slot + 1, mode, count]
        }
        ButtonAction::Disabled => [0x50, 0x01, 0, 0],
        ButtonAction::Raw(code) => {
            let known = matches!(
                code[0],
                0x11 | 0x12 | 0x21 | 0x22 | 0x31 | 0x32 | 0x41 | 0x42 | 0x50 | 0x70
            );
            if !known && *code != [0; 4] {
                return Err(invalid(format!(
                    "raw button code {:02x?} has an unknown type byte",
                    code
                )));
            }
            *code
        }
    })
}

/// Decode the 16 button positions from a matrix block (>= 64 bytes).
pub fn decode_matrix(raw: &[u8]) -> Result<Vec<ButtonAction>, HalError> {
    if raw.len() < BUTTON_COUNT * 4 {
        return Err(proto(format!(
            "matrix block too short: {} bytes",
            raw.len()
        )));
    }
    Ok(raw
        .chunks_exact(4)
        .take(BUTTON_COUNT)
        .map(|c| decode_action([c[0], c[1], c[2], c[3]]))
        .collect())
}

/// Patch a copy of `raw` (>= 80 bytes) with `actions` (exactly 16). Positions whose
/// decoded action is unchanged keep their original bytes. Returns 80 bytes, or 81
/// (marker 0xA5 at data[80]) when `dongle`.
pub fn encode_matrix(
    raw: &[u8],
    actions: &[ButtonAction],
    dongle: bool,
) -> Result<Vec<u8>, HalError> {
    if raw.len() < MATRIX_LEN {
        return Err(proto(format!(
            "matrix block too short: {} bytes",
            raw.len()
        )));
    }
    if actions.len() != BUTTON_COUNT {
        return Err(invalid(format!(
            "expected {BUTTON_COUNT} button actions, got {}",
            actions.len()
        )));
    }
    let mut out = raw[..MATRIX_LEN].to_vec();
    for (i, a) in actions.iter().enumerate() {
        let o = i * 4;
        let cur = [out[o], out[o + 1], out[o + 2], out[o + 3]];
        if decode_action(cur) == *a {
            continue;
        }
        if let ButtonAction::Raw(code) = a {
            // Never invent bytes: a changed position may only receive a raw code that
            // was observed on the device (any position of the freshly read matrix) or
            // is a documented factory default.
            // Only the 16 used positions count (positions 16..19 are padding zeros), and an
            // all-zero code is never invented for a position that did not already hold it.
            let seen = *code != [0; 4]
                && (raw[..BUTTON_COUNT * 4].chunks_exact(4).any(|c| c == code)
                    || *code == FACTORY_RAW_DEFAULT);
            if !seen {
                return Err(HalError::Unsupported(format!(
                    "raw button code {code:02x?} was not read from the device; refusing to write unobserved bytes"
                )));
            }
        }
        out[o..o + 4].copy_from_slice(&encode_action(a)?);
    }
    if dongle {
        out.push(MATRIX_MARKER);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpi_code_math() {
        assert_eq!(code_to_dpi(19), 1000);
        assert_eq!(code_to_dpi(519), 26000);
        assert_eq!(dpi_to_code(50), 0);
        assert_eq!(dpi_to_code(26000), 519);
    }

    #[test]
    fn action_roundtrip() {
        use ButtonAction::*;
        for a in [
            Mouse(MouseButton::Back),
            ScrollUp,
            ScrollDown,
            Key {
                modifiers: Modifiers(3),
                keys: [4, 5],
            },
            MultiClick {
                button: MouseButton::Left,
                count: 2,
                interval_ms: 0x32,
            },
            FireKey {
                key: 4,
                count: 3,
                interval_ms: 20,
            },
            Special(SpecialFunction::DpiLock(800)),
            Special(SpecialFunction::LightingToggle),
            Special(SpecialFunction::DpiCycle),
            Macro {
                slot: 19,
                repeat: MacroRepeat::Times(3),
            },
            Macro {
                slot: 0,
                repeat: MacroRepeat::WhileHeld,
            },
            Disabled,
        ] {
            assert_eq!(decode_action(encode_action(&a).unwrap()), a);
        }
        assert_eq!(
            encode_action(&ButtonAction::MultiClick {
                button: MouseButton::Left,
                count: 2,
                interval_ms: 50
            })
            .unwrap(),
            [0x31, 1, 0x32, 2]
        );
    }

    #[test]
    fn unsupported_stays_unsupported() {
        assert_eq!(
            encode_action(&ButtonAction::Special(SpecialFunction::PollingRateCycle)).unwrap(),
            [0x50, 0x04, 0, 0]
        );
        assert_eq!(
            encode_action(&ButtonAction::Special(SpecialFunction::LightingCycle)).unwrap(),
            [0x50, 0x07, 0, 0]
        );
        assert_eq!(
            encode_action(&ButtonAction::Media(MediaKey::Mute)).unwrap(),
            [0x21, 0, 0xEF, 0]
        );
        assert_eq!(
            encode_action(&ButtonAction::Media(MediaKey::VolumeDown)).unwrap(),
            [0x21, 0, 0xEE, 0]
        );
        // legacy keyboard usages decode to Media; the vendor bitmap only does when the key
        // has no working keyboard-path form (otherwise it stays Raw, see `decode_action`)
        assert_eq!(
            decode_action([0x21, 0, 0x81, 0]),
            ButtonAction::Media(MediaKey::VolumeDown)
        );
        assert_eq!(
            decode_action([0x22, 0x10, 0, 0]),
            ButtonAction::Raw([0x22, 0x10, 0, 0])
        );
        assert_eq!(
            decode_action([0x22, 0, 0x10, 0]),
            ButtonAction::Media(MediaKey::Email)
        );
        // a plain key with a modifier or second key stays a key
        assert_eq!(
            decode_action([0x21, 0x01, 0xEE, 0]),
            ButtonAction::Key {
                modifiers: Modifiers(1),
                keys: [0xEE, 0]
            }
        );
        assert_eq!(
            encode_action(&ButtonAction::Media(MediaKey::Email)).unwrap(),
            [0x22, 0, 0x10, 0]
        );
        assert_eq!(
            encode_action(&ButtonAction::Media(MediaKey::MediaPlayer)).unwrap(),
            [0x22, 0, 0x01, 0]
        );
        assert_eq!(
            encode_action(&ButtonAction::Media(MediaKey::WebFavorites)).unwrap(),
            [0x22, 0, 0, 0x40]
        );
        // every media key round-trips; unknown bitmaps and 50 06/08 stay raw
        for (k, bits) in MEDIA_TABLE {
            let c = encode_action(&ButtonAction::Media(*k)).unwrap();
            assert_eq!(decode_action(c), ButtonAction::Media(*k));
            let vendor = [0x22, bits[0], bits[1], bits[2]];
            if media_linux_usage(*k).is_some() {
                // Vendor encoding is dead on Linux: kept distinct from the working form.
                assert_eq!(decode_action(vendor), ButtonAction::Raw(vendor));
            } else {
                assert_eq!(decode_action(vendor), ButtonAction::Media(*k));
            }
        }
        assert_eq!(MEDIA_TABLE.len(), 18);
        assert_eq!(
            decode_action([0x22, 0x03, 0, 0]),
            ButtonAction::Raw([0x22, 0x03, 0, 0])
        );
        assert_eq!(
            decode_action([0x50, 0x08, 0, 0]),
            ButtonAction::Raw([0x50, 8, 0, 0])
        );
        assert!(matches!(
            encode_action(&ButtonAction::Special(SpecialFunction::DpiLock(26000))),
            Err(HalError::Unsupported(_))
        ));
    }

    #[test]
    fn raw_passthrough_and_unknown() {
        assert_eq!(
            decode_action([0x50, 0x06, 0, 0]),
            ButtonAction::Raw([0x50, 6, 0, 0])
        );
        assert_eq!(
            decode_action([0x99, 1, 2, 3]),
            ButtonAction::Raw([0x99, 1, 2, 3])
        );
        assert!(encode_action(&ButtonAction::Raw([0x99, 1, 2, 3])).is_err());
    }
}

#[cfg(test)]
mod vendor_media_tests {
    use super::*;

    #[test]
    fn vendor_encoded_media_is_rewritten_to_the_keyboard_path() {
        let mut raw = vec![0u8; MATRIX_LEN];
        raw[60..64].copy_from_slice(&[0x22, 0x80, 0x00, 0x00]);
        let mut actions = decode_matrix(&raw).unwrap();
        // Reads back as an explicit vendor code, not as the working media key.
        assert_eq!(actions[15], ButtonAction::Raw([0x22, 0x80, 0, 0]));
        actions[15] = ButtonAction::Media(MediaKey::VolumeDown);
        let out = encode_matrix(&raw, &actions, true).unwrap();
        assert_eq!(&out[60..64], &[0x21, 0x00, 0xEE, 0x00]);
        assert_eq!(out[80], MATRIX_MARKER);
    }
}
