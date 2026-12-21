//! In-memory simulator of the Redragon M811, seeded from a read-only dump of a
//! real dongle (tests/fixtures). It answers like the real device and rejects
//! anything outside the driver's allowlist, so driver bugs show up as errors.

use crate::HalError;
use crate::transport::mock::DeviceSim;
use std::sync::{Arc, Mutex};
use tuxmouse_core::model::ConnectionMode;

const GENERAL_FIXTURE: &str = include_str!("../tests/fixtures/m811_002f_general.hex");
const MATRIX_FIXTURE: &str = include_str!("../tests/fixtures/m811_002f_matrix.hex");
const PSD_FIXTURE: &str = include_str!("../tests/fixtures/m811_002f_psd.hex");
const BATTERY_FIXTURE: &str = include_str!("../tests/fixtures/m811_002f_battery.hex");

const AREA: usize = 512;
const HEADER: usize = 8;
const FRAME: usize = 520;

/// Parse whitespace separated hex bytes.
pub fn parse_hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|t| u8::from_str_radix(t, 16).expect("hex fixture"))
        .collect()
}

/// Live knobs of the simulated mouse (shared with the test / worker).
#[derive(Debug, Clone)]
pub struct SimControl {
    /// `false` = dongle present, mouse asleep (0x80 reports offline, data transfers time out).
    pub online: bool,
    pub battery_percent: u8,
    pub charging: bool,
    /// Number of frames the device accepted that wrote state (for assertions).
    pub writes_accepted: usize,
    /// Pending device-side DPI stage change (0-based), applied to the simulated mouse on
    /// its next command, as if the DPI button had been pressed. Ignored if out of range.
    pub press_dpi_stage: Option<usize>,
}

/// Cloneable handle to the simulator's [`SimControl`].
#[derive(Debug, Clone)]
pub struct SimHandle(Arc<Mutex<SimControl>>);

impl SimHandle {
    pub fn get(&self) -> SimControl {
        self.0.lock().unwrap().clone()
    }
    pub fn update(&self, f: impl FnOnce(&mut SimControl)) {
        f(&mut self.0.lock().unwrap());
    }
    /// Simulate pressing the mouse's DPI button so that stage `idx` (0-based) is active.
    pub fn set_active_stage(&self, idx: usize) {
        self.update(|c| c.press_dpi_stage = Some(idx));
    }
}

#[derive(Clone)]
struct ModeStore {
    general: Vec<u8>,
    matrix: Vec<u8>,
    macros: Vec<Vec<u8>>, // 20 slots, data areas
}

impl ModeStore {
    fn factory() -> Self {
        let mut general = vec![0u8; AREA];
        let g = parse_hex(GENERAL_FIXTURE);
        general[..g.len() - HEADER].copy_from_slice(&g[HEADER..]);
        let mut matrix = vec![0u8; AREA];
        let m = parse_hex(MATRIX_FIXTURE);
        matrix[..m.len() - HEADER].copy_from_slice(&m[HEADER..]);
        ModeStore {
            general,
            matrix,
            macros: vec![vec![0u8; AREA]; 20],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    None,
    Cmd([u8; 8]),
}

/// Simulated M811 (PID 0x002E wired or 0x002F dongle).
pub struct SimulatedM811 {
    mode: ConnectionMode,
    /// Index 0 = wired, 1 = dongle. Only the mode selected by PID is reachable.
    store: [ModeStore; 2],
    ctrl: SimHandle,
    pending_cmd: Pending,
    pending_data: Option<Vec<u8>>,
}

impl SimulatedM811 {
    pub fn new(pid: u16) -> Result<Self, HalError> {
        let mode = match pid {
            0x002E => ConnectionMode::Wired,
            0x002F => ConnectionMode::Wireless,
            other => {
                return Err(HalError::Unsupported(format!(
                    "simulator has no model for pid {other:04x}"
                )));
            }
        };
        let batt = parse_hex(BATTERY_FIXTURE);
        let ctrl = SimHandle(Arc::new(Mutex::new(SimControl {
            online: true,
            battery_percent: batt[3],
            charging: batt[2] == 0x10,
            writes_accepted: 0,
            press_dpi_stage: None,
        })));
        Ok(Self {
            mode,
            store: [ModeStore::factory(), ModeStore::factory()],
            ctrl,
            pending_cmd: Pending::None,
            pending_data: None,
        })
    }

    /// Starts the simulated mouse with the lighting mode byte (general block 0x3d) already
    /// set, as if the vendor app or the mouse's own effect button had selected it.
    pub fn with_lighting_mode(mut self, mode: u8) -> Self {
        for st in &mut self.store {
            st.general[0x3d] = mode;
        }
        self
    }

    /// Convenience: the dongle simulator the worker uses.
    pub fn dongle() -> Self {
        Self::new(0x002F).expect("known pid")
    }

    pub fn handle(&self) -> SimHandle {
        self.ctrl.clone()
    }

    pub fn pid(&self) -> u16 {
        match self.mode {
            ConnectionMode::Wired => 0x002E,
            ConnectionMode::Wireless => 0x002F,
        }
    }

    fn idx(&self) -> usize {
        usize::from(self.mode == ConnectionMode::Wireless)
    }
    fn general_op(&self) -> u8 {
        if self.idx() == 0 { 0x11 } else { 0x21 }
    }
    fn matrix_op(&self) -> u8 {
        if self.idx() == 0 { 0x12 } else { 0x22 }
    }
    fn reject(what: String) -> HalError {
        HalError::Protocol(format!("simulator rejected {what}"))
    }

    fn handle_cmd(&mut self, data: &[u8]) -> Result<(), HalError> {
        if data.len() != 8 || data[5..8] != [0, 0, 0] || data[3] != 0 || data[4] != 0 {
            return Err(Self::reject(format!("malformed command frame {data:02x?}")));
        }
        let (op, p1) = (data[1], data[2]);
        let i = self.idx();
        let pressed = self.ctrl.0.lock().unwrap().press_dpi_stage.take();
        if let Some(s) = pressed {
            let b = &mut self.store[i].general[3];
            if s < usize::from(*b & 0x0f) {
                *b = (((s + 1) as u8) << 4) | (*b & 0x0f);
            }
        }
        let online = self.ctrl.get().online;
        match op {
            0x01 if p1 == 0 => {
                let mut r = parse_hex(PSD_FIXTURE);
                r.resize(8, 0);
                self.pending_cmd = Pending::Cmd(r.try_into().unwrap());
            }
            0x80 if p1 == 0 => {
                let v = u8::from(online);
                self.pending_cmd = Pending::Cmd([5, 0x80, v, v, 0, 0, 0, 0]);
            }
            0x90 if p1 == 0 => {
                let c = self.ctrl.get();
                self.pending_cmd = Pending::Cmd([
                    5,
                    0x90,
                    if c.charging { 0x10 } else { 0x11 },
                    c.battery_percent,
                    0,
                    0,
                    0,
                    0,
                ]);
            }
            o if (o == self.general_op() || o == self.matrix_op()) && p1 == 0 => {
                if !online {
                    return Err(HalError::Timeout);
                }
                let src = if o == self.general_op() {
                    &self.store[i].general
                } else {
                    &self.store[i].matrix
                };
                let mut frame = vec![0u8; FRAME];
                frame[0] = 8;
                frame[1] = o;
                frame[HEADER..].copy_from_slice(src);
                self.pending_data = Some(frame);
            }
            0x31 if (1..=20).contains(&p1) => {
                if !online {
                    return Err(HalError::Timeout);
                }
                let mut frame = vec![0u8; FRAME];
                frame[0] = 8;
                frame[1] = 0x31;
                frame[HEADER..].copy_from_slice(&self.store[i].macros[usize::from(p1) - 1]);
                self.pending_data = Some(frame);
            }
            0x40 if p1 == 1 => {
                // Restore this mode's factory state; no reply.
                self.store[i] = ModeStore::factory();
            }
            _ => {
                return Err(Self::reject(format!(
                    "command 0x{op:02x} p1=0x{p1:02x} (not in allowlist)"
                )));
            }
        }
        Ok(())
    }

    fn handle_data(&mut self, data: &[u8]) -> Result<(), HalError> {
        if data.len() != FRAME || data[4..8] != [0, 0, 0, 0] {
            return Err(Self::reject(format!(
                "malformed data frame ({} bytes)",
                data.len()
            )));
        }
        if !self.ctrl.get().online {
            return Err(HalError::Timeout);
        }
        let op = data[1];
        let len = u16::from_be_bytes([data[2], data[3]]);
        let area = &data[HEADER..];
        let i = self.idx();
        if op == self.general_op() {
            if len != 0x0092 {
                return Err(Self::reject(format!(
                    "general write with length field {len:#06x}"
                )));
            }
            if area[0] != 0x64 || area[0x90] != 0xA5 {
                return Err(Self::reject(
                    "general write without the 0x64/0xA5 markers".into(),
                ));
            }
            crate::drivers::m811::codec::validate_general(area)
                .map_err(|e| Self::reject(format!("insane general block: {e}")))?;
            // Hardware-forbidden changes the driver must never make (HARDWARE_VERIFICATION.md):
            // bytes 0x41..0x43 are ignored by the firmware, modes 4/8/9 light nothing, and
            // Steady preset indices above 7 are unknown. Unchanged values are fine. (Mode 6
            // is gated by the driver's experimental flag, which the device cannot see.)
            let old = &self.store[i].general;
            if area[0x41..0x44] != old[0x41..0x44] {
                return Err(Self::reject(
                    "general write changes bytes 0x41..0x43 (ignored by the firmware)".into(),
                ));
            }
            let (mode, old_mode) = (area[0x3d], old[0x3d]);
            if matches!(mode, 4 | 8 | 9) && mode != old_mode {
                return Err(Self::reject(format!(
                    "general write switches to lighting mode {mode} (lights nothing on this firmware)"
                )));
            }
            let (nib, old_nib) = (area[0x40] & 0x0f, old[0x40] & 0x0f);
            if nib > 7 && nib != old_nib {
                return Err(Self::reject(format!(
                    "general write sets Steady colour index {nib} (only 0..=7 are known)"
                )));
            }
            // Byte 0x90 reads back whatever was last written (hardware-verified); only the
            // factory fixture value is 0x03.
            self.store[i].general = area.to_vec();
        } else if op == self.matrix_op() {
            if len != 0x0050 {
                return Err(Self::reject(format!(
                    "matrix write with length field {len:#06x}"
                )));
            }
            if self.mode == ConnectionMode::Wireless && area[80] != 0xA5 {
                return Err(Self::reject(
                    "dongle matrix write without 0xA5 marker at data[80]".into(),
                ));
            }
            let mut stored = area.to_vec();
            stored[80] = 0; // reads back 0
            self.store[i].matrix = stored;
        } else if op == 0x30 {
            if len != 0x0200 || !(1..=20).contains(&area[0]) {
                return Err(Self::reject("macro write with bad length/index".into()));
            }
            self.store[i].macros[usize::from(area[0]) - 1] = area.to_vec();
        } else {
            return Err(Self::reject(format!(
                "data write op 0x{op:02x} (not in allowlist)"
            )));
        }
        self.ctrl.update(|c| c.writes_accepted += 1);
        Ok(())
    }
}

impl DeviceSim for SimulatedM811 {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        match data.first() {
            Some(5) => self.handle_cmd(data),
            Some(8) => self.handle_data(data),
            other => Err(Self::reject(format!("set_feature on report {other:?}"))),
        }
    }

    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        let reply: Vec<u8> = match buf.first() {
            Some(5) => match std::mem::replace(&mut self.pending_cmd, Pending::None) {
                Pending::Cmd(r) => r.to_vec(),
                Pending::None => {
                    return Err(Self::reject(
                        "get_feature(5) without a pending command".into(),
                    ));
                }
            },
            Some(8) => self
                .pending_data
                .take()
                .ok_or_else(|| Self::reject("get_feature(8) without a pending read".into()))?,
            other => return Err(Self::reject(format!("get_feature on report {other:?}"))),
        };
        let n = reply.len().min(buf.len());
        buf[..n].copy_from_slice(&reply[..n]);
        Ok(n)
    }

    fn next_input(&mut self, _buf: &mut [u8]) -> Option<usize> {
        None
    }
}
