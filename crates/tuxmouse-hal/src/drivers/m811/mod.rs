//! Redragon M811 RGB Pro driver (SinoWealth 258a:002e wired / 258a:002f 2.4 GHz dongle).
//!
//! ALL device output goes through [`M811Driver::send_cmd`] / [`M811Driver::send_data`],
//! which enforce a hard-coded allowlist before any I/O (see [`cmd_allowed`] and
//! [`data_allowed`]). Report 6 is never touched. Unknown opcodes can never be sent.

pub mod codec;
pub mod info;
pub mod macros;

use self::codec::{GENERAL_LEN, MATRIX_LEN};
use self::info::{BUTTON_COUNT, M811, MAX_MACROS, PID_DONGLE, PID_WIRED};
use super::MouseDriver;
use crate::{HalError, Transport};
use std::time::Duration;
use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::model::{ButtonAction, ConnectionMode, DeviceConfig, DeviceStatus, Macro};

const REPORT_CMD: u8 = 5;
const REPORT_DATA: u8 = 8;
const CMD_LEN: usize = 8;
const DATA_FRAME_LEN: usize = 520;
const HEADER_LEN: usize = 8;
const PSD: [u8; 4] = [0x32, 0x39, 0x31, 0x31];

const OP_PSD: u8 = 0x01;
const OP_MACRO_READ: u8 = 0x31;
const OP_MACRO_WRITE: u8 = 0x30;
const OP_RESET: u8 = 0x40;
const OP_ONLINE: u8 = 0x80;
const OP_BATTERY: u8 = 0x90;

fn general_op(c: ConnectionMode) -> u8 {
    match c {
        ConnectionMode::Wired => 0x11,
        ConnectionMode::Wireless => 0x21,
    }
}
fn matrix_op(c: ConnectionMode) -> u8 {
    match c {
        ConnectionMode::Wired => 0x12,
        ConnectionMode::Wireless => 0x22,
    }
}

/// Allowlist for report-5 commands. `reset_authorized` is only ever true when called
/// from [`M811Driver::factory_reset`].
pub fn cmd_allowed(conn: ConnectionMode, op: u8, p1: u8, reset_authorized: bool) -> bool {
    match op {
        OP_PSD | OP_ONLINE | OP_BATTERY => p1 == 0,
        o if o == general_op(conn) || o == matrix_op(conn) => p1 == 0,
        OP_MACRO_READ => (1..=MAX_MACROS as u8).contains(&p1),
        OP_RESET => reset_authorized && p1 == 1,
        _ => false,
    }
}

/// Whether switching the LED mode byte to `mode` is permitted: {0,1,2,3,5,7}.
/// 4/8/9 render nothing and 6 ("Colorful Steady") does not work on the M811
/// (both observed on hardware, see docs/re/HARDWARE_VERIFICATION.md), so they are
/// never written, with or without `experimental`.
pub fn lighting_mode_allowed(mode: u8) -> bool {
    matches!(mode, 0 | 1 | 2 | 3 | 5 | 7)
}

/// Allowlist for report-8 data writes.
pub fn data_allowed(conn: ConnectionMode, op: u8, experimental: bool) -> bool {
    op == general_op(conn) || op == matrix_op(conn) || (op == OP_MACRO_WRITE && experimental)
}

/// Delays and retry policy. The vendor app uses 20 ms between SetFeature and GetFeature
/// and 3 retries 200 ms apart.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    pub cmd_delay: Duration,
    pub write_settle: Duration,
    pub reset_settle: Duration,
    pub retry_delay: Duration,
    pub retries: u32,
}

impl Timing {
    pub const REAL: Timing = Timing {
        cmd_delay: Duration::from_millis(20),
        write_settle: Duration::from_millis(100),
        reset_settle: Duration::from_millis(500),
        retry_delay: Duration::from_millis(200),
        retries: 3,
    };
    /// No sleeping (simulator / tests).
    pub const FAST: Timing = Timing {
        cmd_delay: Duration::ZERO,
        write_settle: Duration::ZERO,
        reset_settle: Duration::ZERO,
        retry_delay: Duration::ZERO,
        retries: 3,
    };
}

/// Marks a protocol error from verifying a write: earlier writes (or this one) may
/// already have landed.
fn after_write(e: HalError) -> HalError {
    match e {
        HalError::Protocol(m) => HalError::Protocol(format!(
            "{m}; the mouse may be partly updated, re-read it before trying again"
        )),
        other => other,
    }
}

pub struct M811Driver {
    transport: Box<dyn Transport>,
    conn: ConnectionMode,
    experimental: bool,
    timing: Timing,
    psd_checked: bool,
    /// Last general block read from the device that passed validation.
    raw_general: Option<Vec<u8>>,
    macros: Vec<Macro>,
    /// The config the caller last saw (from `read_config`, or the last successful write).
    /// Edits are computed as deltas against this base and applied onto a fresh device
    /// read, so changes the mouse made by itself (DPI stage, LED mode, rate) are not
    /// reverted by an unrelated Apply.
    base: Option<DeviceConfig>,
}

/// Registry constructor.
pub fn new_boxed(
    transport: Box<dyn Transport>,
    pid: u16,
) -> Result<Box<dyn MouseDriver>, HalError> {
    Ok(Box::new(M811Driver::new(transport, pid)?))
}

impl M811Driver {
    pub fn new(transport: Box<dyn Transport>, pid: u16) -> Result<Self, HalError> {
        let conn = match pid {
            PID_WIRED => ConnectionMode::Wired,
            PID_DONGLE => ConnectionMode::Wireless,
            other => {
                return Err(HalError::Unsupported(format!(
                    "product id {other:04x} is not an M811"
                )));
            }
        };
        Ok(Self {
            transport,
            conn,
            experimental: false,
            timing: Timing::REAL,
            psd_checked: false,
            raw_general: None,
            macros: Vec::new(),
            base: None,
        })
    }

    pub fn with_timing(mut self, t: Timing) -> Self {
        self.timing = t;
        self
    }

    pub fn is_experimental(&self) -> bool {
        self.experimental
    }

    /// Last raw general block (validated), for diagnostics.
    pub fn cached_general(&self) -> Option<&[u8]> {
        self.raw_general.as_deref()
    }

    // ---- choke point -----------------------------------------------------

    fn tx_set(&mut self, frame: &[u8]) -> Result<(), HalError> {
        let mut attempt = 0;
        loop {
            match self.transport.set_feature(frame) {
                Err(e @ (HalError::Io(_) | HalError::Timeout))
                    if attempt + 1 < self.timing.retries =>
                {
                    log::debug!("set_feature failed ({e}), retrying");
                    attempt += 1;
                    std::thread::sleep(self.timing.retry_delay);
                }
                other => return other,
            }
        }
    }

    fn tx_get(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        let mut attempt = 0;
        loop {
            match self.transport.get_feature(buf) {
                Err(e @ (HalError::Io(_) | HalError::Timeout))
                    if attempt + 1 < self.timing.retries =>
                {
                    log::debug!("get_feature failed ({e}), retrying");
                    attempt += 1;
                    std::thread::sleep(self.timing.retry_delay);
                }
                other => return other,
            }
        }
    }

    /// Single choke point for report-5 output.
    pub(crate) fn send_cmd(&mut self, op: u8, p1: u8) -> Result<(), HalError> {
        self.send_cmd_gated(op, p1, false)
    }

    fn send_cmd_gated(&mut self, op: u8, p1: u8, reset_authorized: bool) -> Result<(), HalError> {
        if !cmd_allowed(self.conn, op, p1, reset_authorized) {
            return Err(HalError::Unsupported(format!(
                "command 0x{op:02x}/0x{p1:02x} is not in the safe allowlist"
            )));
        }
        let frame = [REPORT_CMD, op, p1, 0, 0, 0, 0, 0];
        self.tx_set(&frame)
    }

    /// Single choke point for report-8 output. `payload` is the data area content
    /// (zero padded to 512 bytes here).
    pub(crate) fn send_data(&mut self, op: u8, payload: &[u8]) -> Result<(), HalError> {
        if !data_allowed(self.conn, op, self.experimental) {
            return Err(HalError::Unsupported(format!(
                "data write 0x{op:02x} is not allowed"
            )));
        }
        let len_field: u16 = if op == general_op(self.conn) {
            codec::validate_general(payload)?;
            if payload.len() != GENERAL_LEN
                || payload[codec::OFF_HEAD_MARKER] != codec::HEAD_MARKER
                || payload[codec::OFF_TAIL_MARKER] != codec::TAIL_MARKER
            {
                return Err(HalError::Protocol(
                    "general block must be 146 bytes with vendor markers applied".into(),
                ));
            }
            0x0092
        } else if op == matrix_op(self.conn) {
            let dongle = self.conn == ConnectionMode::Wireless;
            let want = MATRIX_LEN + usize::from(dongle);
            if payload.len() != want
                || (dongle && payload[codec::MATRIX_MARKER_OFFSET] != codec::MATRIX_MARKER)
            {
                return Err(HalError::Protocol(format!(
                    "matrix payload must be {want} bytes (marker on dongle)"
                )));
            }
            0x0050
        } else {
            if payload.len() != macros::RECORD_LEN || !(1..=MAX_MACROS as u8).contains(&payload[0])
            {
                return Err(HalError::Protocol(
                    "macro payload must be 511 bytes with index 1..=20".into(),
                ));
            }
            0x0200
        };
        let mut frame = vec![0u8; DATA_FRAME_LEN];
        frame[0] = REPORT_DATA;
        frame[1] = op;
        frame[2..4].copy_from_slice(&len_field.to_be_bytes());
        frame[HEADER_LEN..HEADER_LEN + payload.len()].copy_from_slice(payload);
        self.tx_set(&frame)
    }

    // ---- reads ----------------------------------------------------------

    fn read_cmd(&mut self, op: u8, p1: u8) -> Result<[u8; CMD_LEN], HalError> {
        self.send_cmd(op, p1)?;
        std::thread::sleep(self.timing.cmd_delay);
        let mut buf = [0u8; CMD_LEN];
        buf[0] = REPORT_CMD;
        let n = self.tx_get(&mut buf)?;
        if n < 4 || buf[0] != REPORT_CMD || buf[1] != op {
            return Err(HalError::Protocol(format!(
                "bad reply to command 0x{op:02x}: {:02x?}",
                &buf[..n.min(CMD_LEN)]
            )));
        }
        Ok(buf)
    }

    /// Returns the data area (header stripped).
    fn read_data(&mut self, op: u8, p1: u8) -> Result<Vec<u8>, HalError> {
        self.send_cmd(op, p1)?;
        std::thread::sleep(self.timing.cmd_delay);
        let mut buf = vec![0u8; DATA_FRAME_LEN];
        buf[0] = REPORT_DATA;
        let n = self.tx_get(&mut buf)?;
        if n <= HEADER_LEN || buf[0] != REPORT_DATA || buf[1] != op {
            return Err(HalError::Protocol(format!(
                "bad data reply to 0x{op:02x}: {} bytes, header {:02x?}",
                n,
                &buf[..n.min(HEADER_LEN)]
            )));
        }
        buf.truncate(n);
        buf.drain(..HEADER_LEN);
        Ok(buf)
    }

    fn read_general_raw(&mut self) -> Result<Vec<u8>, HalError> {
        let op = general_op(self.conn);
        let mut data = self.read_data(op, 0)?;
        if let Err(e) = codec::validate_general(&data) {
            self.raw_general = None;
            return Err(e);
        }
        data.truncate(GENERAL_LEN);
        self.raw_general = Some(data.clone());
        Ok(data)
    }

    fn read_matrix_raw(&mut self) -> Result<Vec<u8>, HalError> {
        let op = matrix_op(self.conn);
        let mut data = self.read_data(op, 0)?;
        if data.len() < MATRIX_LEN {
            return Err(HalError::Protocol(format!(
                "matrix reply too short: {}",
                data.len()
            )));
        }
        data.truncate(MATRIX_LEN);
        Ok(data)
    }

    fn read_macro(&mut self, idx: u8) -> Result<Macro, HalError> {
        let data = self.read_data(OP_MACRO_READ, idx)?;
        macros::decode_macro(&format!("Macro {idx}"), &data)
    }

    /// Unreadable slots read as empty; only a disconnect is an error.
    fn read_macros(&mut self) -> Result<Vec<Macro>, HalError> {
        let mut out = Vec::new();
        for idx in 1..=MAX_MACROS as u8 {
            match self.read_macro(idx) {
                Ok(m) => out.push(m),
                Err(HalError::Disconnected) => return Err(HalError::Disconnected),
                Err(e) => {
                    log::warn!("macro {idx} unreadable ({e}); treating as empty");
                    out.push(Macro {
                        name: format!("Macro {idx}"),
                        events: Vec::new(),
                    });
                }
            }
        }
        while out.last().is_some_and(|m| m.events.is_empty()) {
            out.pop();
        }
        Ok(out)
    }

    fn ensure_psd(&mut self) -> Result<(), HalError> {
        if self.psd_checked {
            return Ok(());
        }
        let r = self.read_cmd(OP_PSD, 0)?;
        if r[2..6] != PSD {
            return Err(HalError::Protocol(format!(
                "device identity {:02x?} does not match the M811 (expected {:02x?}); refusing to write",
                &r[2..6],
                PSD
            )));
        }
        self.psd_checked = true;
        Ok(())
    }

    /// Identity string for the status. Once the expected identity has been seen it is not
    /// asked for again; any other reply is never cached.
    fn firmware_id(&mut self) -> Result<String, HalError> {
        let mut id = PSD;
        if !self.psd_checked {
            id.copy_from_slice(&self.read_cmd(OP_PSD, 0)?[2..6]);
            self.psd_checked = id == PSD;
        }
        Ok(if id.iter().all(|b| b.is_ascii_graphic()) {
            String::from_utf8_lossy(&id).into_owned()
        } else {
            id.iter().map(|b| format!("{b:02x}")).collect()
        })
    }

    fn assemble(
        &self,
        general: &[u8],
        matrix: &[u8],
        macros: Vec<Macro>,
    ) -> Result<DeviceConfig, HalError> {
        let (polling_rate, dpi, lighting) = codec::decode_general(general)?;
        let buttons = codec::decode_matrix(matrix)?;
        Ok(DeviceConfig {
            polling_rate,
            dpi,
            lighting,
            buttons,
            macros,
        })
    }
}

impl MouseDriver for M811Driver {
    fn model(&self) -> &'static ModelInfo {
        &M811
    }

    fn connection(&self) -> ConnectionMode {
        self.conn
    }

    fn set_experimental(&mut self, enabled: bool) {
        self.experimental = enabled;
    }

    fn set_fast_timing(&mut self, fast: bool) {
        self.timing = if fast { Timing::FAST } else { Timing::REAL };
    }

    fn read_config(&mut self) -> Result<DeviceConfig, HalError> {
        let general = self.read_general_raw()?;
        let matrix = self.read_matrix_raw()?;
        let macros = if self.experimental {
            self.read_macros()?
        } else {
            Vec::new()
        };
        self.macros = macros.clone();
        let cfg = self.assemble(&general, &matrix, macros)?;
        self.base = Some(cfg.clone());
        Ok(cfg)
    }

    fn write_config(&mut self, cfg: &DeviceConfig) -> Result<(), HalError> {
        if cfg.buttons.len() != BUTTON_COUNT {
            return Err(HalError::InvalidInput(format!(
                "expected {BUTTON_COUNT} buttons, got {}",
                cfg.buttons.len()
            )));
        }
        if cfg.macros.len() > MAX_MACROS {
            return Err(HalError::InvalidInput(format!(
                "at most {MAX_MACROS} macros"
            )));
        }
        if !self.experimental && cfg.macros != self.macros {
            return Err(HalError::Unsupported(
                "writing onboard macros requires the experimental option".into(),
            ));
        }
        self.ensure_psd()?;
        // Fresh, validated reads; a failed validation aborts before anything is written.
        let cur_general = self.read_general_raw()?;
        let cur_matrix = self.read_matrix_raw()?;
        // Only fields the caller changed relative to the config it was editing are applied;
        // everything else keeps the fresh device value.
        let fresh_buttons = codec::decode_matrix(&cur_matrix)?;
        let (rate, dpi, lighting, mut buttons) = {
            let (fr, fd, fl) = codec::decode_general(&cur_general)?;
            match self.base.as_ref() {
                Some(b) => merge_onto_fresh(b, cfg, (fr, fd, fl, fresh_buttons.clone())),
                None => (
                    cfg.polling_rate,
                    cfg.dpi.clone(),
                    cfg.lighting.clone(),
                    cfg.buttons.clone(),
                ),
            }
        };
        // Slots that are not buttons always keep what the mouse holds.
        M811.keep_fixed_buttons(&mut buttons, &fresh_buttons);
        // Encode everything before sending anything.
        let new_general = codec::encode_general(&cur_general, rate, &dpi, &lighting)?;
        // Mode bytes 0,1,2,3,5,7 are hardware-verified; 4/8/9 render nothing and 6 draws
        // nothing, so the codec refuses all four.
        let (cur_mode, new_mode) = (cur_general[codec::OFF_MODE], new_general[codec::OFF_MODE]);
        if new_mode != cur_mode && !lighting_mode_allowed(new_mode) {
            return Err(HalError::Unsupported(format!(
                "lighting effect {} (mode byte {new_mode}) does not work on this mouse and is never written",
                lighting.effect.label()
            )));
        }
        if !self.experimental {
            for (i, a) in buttons.iter().enumerate() {
                if matches!(a, ButtonAction::Macro { .. })
                    && codec::decode_action([
                        cur_matrix[i * 4],
                        cur_matrix[i * 4 + 1],
                        cur_matrix[i * 4 + 2],
                        cur_matrix[i * 4 + 3],
                    ]) != *a
                {
                    return Err(HalError::Unsupported(
                        "binding a button to a macro requires the experimental option".into(),
                    ));
                }
            }
        }
        let dongle = self.conn == ConnectionMode::Wireless;
        let new_matrix = codec::encode_matrix(&cur_matrix, &buttons, dongle)?;
        let mut macro_writes = Vec::new();
        if self.experimental {
            for (i, m) in cfg.macros.iter().enumerate() {
                if self.macros.get(i) != Some(m) {
                    let idx = i as u8 + 1;
                    // The slot must be readable right now and still hold what the caller
                    // saw; otherwise we could overwrite an unknown on-device macro.
                    let fresh = self.read_macro(idx).map_err(|e| {
                        HalError::Unsupported(format!(
                            "macro slot {idx} cannot be read back ({e}); refusing to overwrite it"
                        ))
                    })?;
                    let seen_empty = self.macros.get(i).is_none_or(|c| c.events.is_empty());
                    // The wire format is lossy, so also compare what both would encode to.
                    let same = match self.macros.get(i) {
                        Some(c) => {
                            c.events == fresh.events
                                || matches!(
                                    (
                                        macros::encode_macro(idx, c),
                                        macros::encode_macro(idx, &fresh),
                                    ),
                                    (Ok(a), Ok(b)) if a == b
                                )
                        }
                        None => fresh.events.is_empty(),
                    };
                    if !same && !(seen_empty && fresh.events.is_empty()) {
                        return Err(HalError::Unsupported(format!(
                            "macro slot {idx} changed on the device since it was read; re-read before writing"
                        )));
                    }
                    macro_writes.push((idx, macros::encode_macro(idx, m)?));
                }
            }
        }

        // `base` is dropped before each send: after a partial failure it no longer describes
        // the device, so the next Apply must write the whole config.
        if !codec::general_equivalent(&new_general, &cur_general) {
            self.base = None;
            self.send_data(general_op(self.conn), &new_general)?;
            std::thread::sleep(self.timing.write_settle);
            let back = self.read_general_raw().map_err(after_write)?;
            if !codec::general_equivalent(&new_general, &back) {
                return Err(after_write(HalError::Protocol(
                    "general block verification failed: device did not keep the written values"
                        .into(),
                )));
            }
        }
        for (idx, rec) in macro_writes {
            self.base = None;
            self.send_data(OP_MACRO_WRITE, &rec)?;
            std::thread::sleep(self.timing.write_settle);
            let back = self.read_data(OP_MACRO_READ, idx).map_err(after_write)?;
            // data[0] of the reply is not hardware-confirmed (the vendor app drops it);
            // log it and compare the payload only.
            log::debug!(
                "macro {idx} readback data[0] = {:#04x}",
                back.first().copied().unwrap_or(0)
            );
            if back.len() < rec.len() || back[1..rec.len()] != rec[1..] {
                return Err(after_write(HalError::Protocol(format!(
                    "macro {idx} verification failed"
                ))));
            }
        }
        if new_matrix[..MATRIX_LEN] != cur_matrix[..MATRIX_LEN] {
            self.base = None;
            self.send_data(matrix_op(self.conn), &new_matrix)?;
            std::thread::sleep(self.timing.write_settle);
            let back = self.read_matrix_raw().map_err(after_write)?;
            if back[..MATRIX_LEN] != new_matrix[..MATRIX_LEN] {
                return Err(after_write(HalError::Protocol(
                    "button matrix verification failed: device did not keep the written values"
                        .into(),
                )));
            }
        }
        if self.experimental {
            self.macros = cfg.macros.clone();
        }
        self.base = Some(cfg.clone());
        Ok(())
    }

    fn read_active_stage(&mut self) -> Result<usize, HalError> {
        // One general-block read; only the stage byte is decoded.
        let data = self.read_data(general_op(self.conn), 0)?;
        let cur = codec::decode_active_stage(&data)?;
        // Keep the stale-base snapshot in step with the device so a later Apply neither
        // reverts the new stage nor mistakes it for a user edit.
        if let Some(b) = self.base.as_mut() {
            if cur < b.dpi.stages.len() {
                b.dpi.current = cur;
            }
        }
        Ok(cur)
    }

    fn read_status(&mut self) -> Result<DeviceStatus, HalError> {
        let firmware_id = Some(self.firmware_id()?);
        let online = if self.conn == ConnectionMode::Wired {
            true
        } else {
            let r = self.read_cmd(OP_ONLINE, 0)?;
            r[2] == 1 && r[3] == 1
        };
        let (mut battery_percent, mut charging) = (None, None);
        if online {
            let r = self.read_cmd(OP_BATTERY, 0)?;
            match r[2] {
                0x10 | 0x11 if r[3] <= 100 => {
                    charging = Some(r[2] == 0x10);
                    battery_percent = Some(r[3]);
                }
                _ => log::warn!("unrecognised battery reply {:02x?}", &r[..4]),
            }
        }
        Ok(DeviceStatus {
            connection: Some(self.conn),
            online,
            battery_percent,
            charging,
            firmware_id,
        })
    }

    fn factory_reset(&mut self) -> Result<(), HalError> {
        self.ensure_psd()?;
        self.send_cmd_gated(OP_RESET, 1, true)?;
        std::thread::sleep(self.timing.reset_settle);
        self.raw_general = None;
        self.macros.clear();
        self.base = None;
        Ok(())
    }
}

type Merged = (
    tuxmouse_core::model::PollingRate,
    tuxmouse_core::model::DpiSettings,
    tuxmouse_core::model::Lighting,
    Vec<tuxmouse_core::model::ButtonAction>,
);

/// Apply the deltas `base -> cfg` onto the fresh device state. Any field the caller did
/// not touch keeps the fresh device value (the mouse changes DPI stage, LED mode and
/// rate on its own).
fn merge_onto_fresh(base: &DeviceConfig, cfg: &DeviceConfig, fresh: Merged) -> Merged {
    let (fr, mut fd, mut fl, mut fb) = fresh;
    let rate = if cfg.polling_rate == base.polling_rate {
        fr
    } else {
        cfg.polling_rate
    };

    let stages_same =
        cfg.dpi.stages == base.dpi.stages && cfg.dpi.xy_independent == base.dpi.xy_independent;
    let dpi = if stages_same {
        if cfg.dpi.current != base.dpi.current && cfg.dpi.current < fd.stages.len() {
            fd.current = cfg.dpi.current;
        }
        fd
    } else {
        let mut d = cfg.dpi.clone();
        if cfg.dpi.current == base.dpi.current && fd.current < d.stages.len() {
            d.current = fd.current;
        }
        d
    };

    if cfg.lighting.effect != base.lighting.effect {
        fl.effect = cfg.lighting.effect;
    }
    for (e, p) in &cfg.lighting.params {
        if base.lighting.params.get(e) != Some(p) {
            fl.params.insert(*e, p.clone());
        }
    }

    for (i, a) in cfg.buttons.iter().enumerate() {
        if base.buttons.get(i) != Some(a) && i < fb.len() {
            fb[i] = a.clone();
        }
    }
    (rate, dpi, fl, fb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmd_allowlist_exhaustive() {
        for conn in [ConnectionMode::Wired, ConnectionMode::Wireless] {
            let (g, m) = if conn == ConnectionMode::Wired {
                (0x11, 0x12)
            } else {
                (0x21, 0x22)
            };
            for op in 0..=255u8 {
                for p1 in 0..=255u8 {
                    for reset in [false, true] {
                        let expected = match op {
                            0x01 | 0x80 | 0x90 => p1 == 0,
                            o if o == g || o == m => p1 == 0,
                            0x31 => (1..=20).contains(&p1),
                            0x40 => reset && p1 == 1,
                            _ => false,
                        };
                        assert_eq!(
                            cmd_allowed(conn, op, p1, reset),
                            expected,
                            "{conn:?} op {op:#x} p1 {p1} reset {reset}"
                        );
                    }
                }
            }
        }
        // Other mode's ops and the mode-3 reads never pass.
        assert!(!cmd_allowed(ConnectionMode::Wired, 0x21, 0, false));
        assert!(!cmd_allowed(ConnectionMode::Wireless, 0x11, 0, false));
        assert!(!cmd_allowed(ConnectionMode::Wireless, 0x31, 0, false));
        assert!(!cmd_allowed(ConnectionMode::Wireless, 0x32, 0, false));
        assert!(!cmd_allowed(ConnectionMode::Wireless, 0x40, 1, false));
    }

    #[test]
    fn data_allowlist_exhaustive() {
        for conn in [ConnectionMode::Wired, ConnectionMode::Wireless] {
            let (g, m) = if conn == ConnectionMode::Wired {
                (0x11, 0x12)
            } else {
                (0x21, 0x22)
            };
            for op in 0..=255u8 {
                for exp in [false, true] {
                    let expected = op == g || op == m || (op == 0x30 && exp);
                    assert_eq!(
                        data_allowed(conn, op, exp),
                        expected,
                        "{conn:?} {op:#x} {exp}"
                    );
                }
            }
        }
    }

    struct NoIo;
    impl Transport for NoIo {
        fn set_feature(&mut self, _: &[u8]) -> Result<(), HalError> {
            panic!("I/O attempted");
        }
        fn get_feature(&mut self, _: &mut [u8]) -> Result<usize, HalError> {
            panic!("I/O attempted");
        }
        fn read_input(&mut self, _: &mut [u8], _: i32) -> Result<usize, HalError> {
            panic!("I/O attempted");
        }
        fn describe(&self) -> String {
            "noio".into()
        }
    }

    #[test]
    fn disallowed_ops_never_reach_transport() {
        let mut d = M811Driver::new(Box::new(NoIo), PID_DONGLE).unwrap();
        for op in 0..=255u8 {
            if !cmd_allowed(ConnectionMode::Wireless, op, 0, false) {
                assert!(d.send_cmd(op, 0).is_err());
            }
            if !data_allowed(ConnectionMode::Wireless, op, false) {
                assert!(d.send_data(op, &[0u8; 146]).is_err());
            }
        }
        // factory reset op via the public choke point is refused.
        assert!(d.send_cmd(0x40, 1).is_err());
        // macro write refused without the experimental flag.
        assert!(d.send_data(0x30, &[1u8; 511]).is_err());
        assert!(M811Driver::new(Box::new(NoIo), 0x1234).is_err());
    }
}
