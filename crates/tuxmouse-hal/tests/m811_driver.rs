//! Driver tests over MockTransport + SimulatedM811 (no hardware).

use tuxmouse_core::model::*;
use tuxmouse_hal::drivers::MouseDriver;
use tuxmouse_hal::drivers::m811::{M811Driver, Timing};
use tuxmouse_hal::transport::mock::{DeviceSim, TrafficLog};
use tuxmouse_hal::{Direction, HalError, MockTransport, SimulatedM811};

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|t| u8::from_str_radix(t, 16).unwrap())
        .collect()
}

fn driver_with(sim: Box<dyn DeviceSim + Send>, pid: u16) -> (M811Driver, TrafficLog) {
    let t = MockTransport::new(sim);
    let log = t.traffic_handle();
    (
        M811Driver::new(Box::new(t), pid)
            .unwrap()
            .with_timing(Timing::FAST),
        log,
    )
}

fn driver(pid: u16) -> (M811Driver, TrafficLog) {
    driver_with(Box::new(SimulatedM811::new(pid).unwrap()), pid)
}

fn outs(log: &TrafficLog) -> Vec<Vec<u8>> {
    log.lock()
        .unwrap()
        .iter()
        .filter(|(d, _)| *d == Direction::Out)
        .map(|(_, f)| f.clone())
        .collect()
}

#[test]
fn read_config_matches_fixture_and_sends_only_reads() {
    let (mut d, log) = driver(0x2f);
    let cfg = d.read_config().unwrap();
    assert_eq!(cfg.polling_rate, PollingRate::Hz125);
    assert_eq!(cfg.dpi.stages.len(), 5);
    assert_eq!(cfg.buttons.len(), 16);
    assert!(cfg.macros.is_empty());
    assert_eq!(
        outs(&log),
        vec![
            vec![5, 0x21, 0, 0, 0, 0, 0, 0],
            vec![5, 0x22, 0, 0, 0, 0, 0, 0]
        ]
    );
}

#[test]
fn wired_uses_wired_opcodes() {
    let (mut d, log) = driver(0x2e);
    d.read_config().unwrap();
    assert_eq!(
        outs(&log),
        vec![
            vec![5, 0x11, 0, 0, 0, 0, 0, 0],
            vec![5, 0x12, 0, 0, 0, 0, 0, 0]
        ]
    );
    assert_eq!(d.connection(), ConnectionMode::Wired);
}

#[test]
fn status_values() {
    let (mut d, _) = driver(0x2f);
    let s = d.read_status().unwrap();
    assert!(s.online);
    assert_eq!(s.battery_percent, Some(32));
    assert_eq!(s.charging, Some(false));
    assert_eq!(s.firmware_id.as_deref(), Some("2911"));
    assert_eq!(s.connection, Some(ConnectionMode::Wireless));
}

#[test]
fn exact_frames_for_a_general_write() {
    let (mut d, log) = driver(0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.dpi.stages[0].x = 1600;
    cfg.dpi.stages[0].y = 1600;
    log.lock().unwrap().clear();
    d.write_config(&cfg).unwrap();

    let mut expected_payload = hex(include_str!("fixtures/m811_002f_general.hex"))[8..].to_vec();
    expected_payload[5] = 31; // 1600/50 - 1
    expected_payload[0x90] = 0xA5;
    let mut frame = vec![0u8; 520];
    frame[..8].copy_from_slice(&[0x08, 0x21, 0x00, 0x92, 0, 0, 0, 0]);
    frame[8..8 + 146].copy_from_slice(&expected_payload);

    let out = outs(&log);
    assert_eq!(
        out,
        vec![
            vec![5, 0x01, 0, 0, 0, 0, 0, 0], // identity check before first write
            vec![5, 0x21, 0, 0, 0, 0, 0, 0],
            vec![5, 0x22, 0, 0, 0, 0, 0, 0],
            frame,
            vec![5, 0x21, 0, 0, 0, 0, 0, 0], // verification read
        ]
    );
    // And the change is visible on a fresh read.
    assert_eq!(d.read_config().unwrap().dpi.stages[0].x, 1600);
}

#[test]
fn matrix_write_frame_has_dongle_marker() {
    let (mut d, log) = driver(0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.buttons[3] = ButtonAction::Key {
        modifiers: Modifiers(0),
        keys: [0x04, 0],
    };
    log.lock().unwrap().clear();
    d.write_config(&cfg).unwrap();
    let writes: Vec<_> = outs(&log).into_iter().filter(|f| f[0] == 8).collect();
    assert_eq!(writes.len(), 1);
    let f = &writes[0];
    assert_eq!(f.len(), 520);
    let mut expected = vec![0u8; 520];
    expected[..8].copy_from_slice(&[8, 0x22, 0x00, 0x50, 0, 0, 0, 0]);
    expected[8..88].copy_from_slice(&hex(include_str!("fixtures/m811_002f_matrix.hex"))[8..88]);
    expected[8 + 12..8 + 16].copy_from_slice(&[0x21, 0, 0x04, 0]);
    expected[8 + 80] = 0xA5;
    assert_eq!(f, &expected);
    // reads back with data[80] == 0 and the edit.
    assert_eq!(d.read_config().unwrap().buttons[3], cfg.buttons[3]);
}

#[test]
fn unchanged_config_writes_nothing() {
    let (mut d, log) = driver(0x2f);
    let cfg = d.read_config().unwrap();
    log.lock().unwrap().clear();
    d.write_config(&cfg).unwrap();
    assert!(
        outs(&log).iter().all(|f| f[0] == 5),
        "no report-8 frames expected"
    );
}

#[test]
fn invalid_config_sends_no_writes() {
    let (mut d, log) = driver(0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.dpi.stages[0].x = 1001;
    log.lock().unwrap().clear();
    assert!(matches!(
        d.write_config(&cfg),
        Err(HalError::InvalidInput(_))
    ));
    assert!(outs(&log).iter().all(|f| f[0] == 5));
    let mut cfg = d.read_config().unwrap();
    cfg.buttons[0] = ButtonAction::FireButton {
        button: MouseButton::Left,
        count: 3,
        interval_ms: 20,
    };
    log.lock().unwrap().clear();
    assert!(matches!(
        d.write_config(&cfg),
        Err(HalError::Unsupported(_))
    ));
    assert!(outs(&log).iter().all(|f| f[0] == 5));
}

#[test]
fn full_edit_roundtrip() {
    let (mut d, _) = driver(0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.polling_rate = PollingRate::Hz1000;
    cfg.dpi.stages.push(DpiStage {
        x: 3200,
        y: 3200,
        color: Rgb::new(1, 2, 3),
    });
    cfg.dpi.current = 5;
    cfg.lighting.effect = LightingEffect::Breathing;
    cfg.lighting
        .params
        .get_mut(&LightingEffect::Breathing)
        .unwrap()
        .speed = 3;
    cfg.buttons[8] = ButtonAction::Special(SpecialFunction::DpiCycle);
    d.write_config(&cfg).unwrap();
    assert_eq!(d.read_config().unwrap(), cfg);
}

/// Wraps the simulator and silently drops data writes (device "ignores" them).
struct DropWrites(SimulatedM811);
impl DeviceSim for DropWrites {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        if data[0] == 8 {
            Ok(())
        } else {
            self.0.on_set_feature(data)
        }
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        self.0.on_get_feature(buf)
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.next_input(buf)
    }
}

#[test]
fn verification_failure_is_protocol_error() {
    let (mut d, _) = driver_with(Box::new(DropWrites(SimulatedM811::dongle())), 0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.polling_rate = PollingRate::Hz500;
    assert!(matches!(
        d.write_config(&cfg),
        Err(HalError::Protocol(m)) if m.contains("partly updated")
    ));
}

/// Garbles every data reply once a data write has been sent.
struct BadReadBack(SimulatedM811, bool);
impl DeviceSim for BadReadBack {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        self.1 |= data[0] == 8;
        self.0.on_set_feature(data)
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        let n = self.0.on_get_feature(buf)?;
        if self.1 && buf[0] == 8 {
            buf[1] = 0;
        }
        Ok(n)
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.next_input(buf)
    }
}

#[test]
fn bad_read_back_reports_partial_update() {
    let sim = BadReadBack(SimulatedM811::dongle(), false);
    let (mut d, _) = driver_with(Box::new(sim), 0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.polling_rate = PollingRate::Hz500;
    assert!(matches!(
        d.write_config(&cfg),
        Err(HalError::Protocol(m)) if m.contains("partly updated")
    ));
}

/// Stalls (EPIPE) the first `.1` set-feature and the first `.2` get-feature calls.
struct Stall(SimulatedM811, u32, u32);
impl Stall {
    fn check(left: &mut u32) -> Result<(), HalError> {
        if *left == 0 {
            return Ok(());
        }
        *left -= 1;
        Err(std::io::Error::from_raw_os_error(nix::errno::Errno::EPIPE as i32).into())
    }
}
impl DeviceSim for Stall {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        Self::check(&mut self.1)?;
        self.0.on_set_feature(data)
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        Self::check(&mut self.2)?;
        self.0.on_get_feature(buf)
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.next_input(buf)
    }
}

#[test]
fn transient_stall_is_retried() {
    let (mut d, _) = driver_with(Box::new(Stall(SimulatedM811::dongle(), 2, 2)), 0x2f);
    d.read_config().unwrap();
    // Three attempts in total, then the error surfaces.
    let (mut d, log) = driver_with(Box::new(Stall(SimulatedM811::dongle(), 3, 0)), 0x2f);
    assert!(matches!(d.read_config(), Err(HalError::Io(_))));
    assert_eq!(outs(&log).len(), 3);
}

/// Corrupts the sensor byte of general reads.
struct BadSensor(SimulatedM811);
impl DeviceSim for BadSensor {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        self.0.on_set_feature(data)
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        let n = self.0.on_get_feature(buf)?;
        if buf[0] == 8 && buf[1] == 0x21 {
            buf[9] = 0x01;
        }
        Ok(n)
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.next_input(buf)
    }
}

#[test]
fn failed_validation_blocks_all_writes() {
    let (mut d, log) = driver_with(Box::new(BadSensor(SimulatedM811::dongle())), 0x2f);
    assert!(matches!(d.read_config(), Err(HalError::Protocol(_))));
    assert!(d.cached_general().is_none());
    let cfg = {
        let (mut good, _) = driver(0x2f);
        good.read_config().unwrap()
    };
    let mut cfg2 = cfg.clone();
    cfg2.polling_rate = PollingRate::Hz1000;
    assert!(matches!(
        d.write_config(&cfg2),
        Err(HalError::Protocol(m)) if !m.contains("partly updated")
    ));
    assert!(outs(&log).iter().all(|f| f[0] == 5));
}

#[test]
fn factory_reset_sends_exact_frame_and_restores() {
    let (mut d, log) = driver(0x2f);
    let orig = d.read_config().unwrap();
    let mut cfg = orig.clone();
    cfg.polling_rate = PollingRate::Hz500;
    cfg.dpi.stages[0].x = 400;
    cfg.dpi.stages[0].y = 400;
    d.write_config(&cfg).unwrap();
    log.lock().unwrap().clear();
    d.factory_reset().unwrap();
    let out = outs(&log);
    assert_eq!(out.last().unwrap(), &vec![5, 0x40, 1, 0, 0, 0, 0, 0]);
    assert_eq!(d.read_config().unwrap(), orig);
}

#[test]
fn macros_need_experimental_flag() {
    let (mut d, log) = driver(0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.macros.push(Macro {
        name: "m".into(),
        events: vec![MacroEvent::KeyDown(4), MacroEvent::KeyUp(4)],
    });
    log.lock().unwrap().clear();
    assert!(matches!(
        d.write_config(&cfg),
        Err(HalError::Unsupported(_))
    ));
    assert!(log.lock().unwrap().is_empty(), "no I/O at all");

    d.set_experimental(true);
    let mut cfg = d.read_config().unwrap();
    cfg.macros.push(Macro {
        name: "Macro 1".into(),
        events: vec![
            MacroEvent::KeyDown(4),
            MacroEvent::Delay(40),
            MacroEvent::KeyUp(4),
        ],
    });
    cfg.buttons[8] = ButtonAction::Macro {
        slot: 0,
        repeat: MacroRepeat::Times(1),
    };
    d.write_config(&cfg).unwrap();
    let back = d.read_config().unwrap();
    assert_eq!(back.macros, cfg.macros);
    assert_eq!(back.buttons[8], cfg.buttons[8]);
    let writes: Vec<_> = outs(&log).into_iter().filter(|f| f[0] == 8).collect();
    assert!(
        writes
            .iter()
            .any(|f| f[1] == 0x30 && f[2..4] == [0x02, 0x00])
    );
}

#[test]
fn sim_rejects_disallowed_frames() {
    let mut sim = SimulatedM811::dongle();
    assert!(sim.on_set_feature(&[5, 0x11, 0, 0, 0, 0, 0, 0]).is_err()); // wired op on dongle
    assert!(sim.on_set_feature(&[5, 0x31, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(sim.on_set_feature(&[5, 0x40, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(sim.on_set_feature(&[5, 0x50, 0, 0, 0, 0, 0, 0]).is_err());
    assert!(sim.on_set_feature(&[6, 0, 0, 0, 0, 0, 0, 0]).is_err());
    let mut buf = [5u8; 8];
    assert!(sim.on_get_feature(&mut buf).is_err()); // nothing pending
    // general write without markers rejected
    let mut f = vec![0u8; 520];
    f[..4].copy_from_slice(&[8, 0x21, 0, 0x92]);
    assert!(sim.on_set_feature(&f).is_err());
}

#[test]
fn offline_sim_status() {
    let sim = SimulatedM811::dongle();
    let h = sim.handle();
    let (mut d, _) = driver_with(Box::new(sim), 0x2f);
    h.update(|c| c.online = false);
    let s = d.read_status().unwrap();
    assert!(!s.online);
    assert_eq!(s.battery_percent, None);
    h.update(|c| {
        c.online = true;
        c.charging = true;
        c.battery_percent = 77;
    });
    let s = d.read_status().unwrap();
    assert_eq!(
        (s.online, s.charging, s.battery_percent),
        (true, Some(true), Some(77))
    );
}

#[test]
fn wired_matrix_write_exact_frame() {
    let (mut d, log) = driver(0x2e);
    let mut cfg = d.read_config().unwrap();
    cfg.buttons[3] = ButtonAction::Key {
        modifiers: Modifiers(0),
        keys: [0x04, 0],
    };
    log.lock().unwrap().clear();
    d.write_config(&cfg).unwrap();
    let writes: Vec<_> = outs(&log).into_iter().filter(|f| f[0] == 8).collect();
    assert_eq!(writes.len(), 1);
    let mut expected = vec![0u8; 520];
    expected[..8].copy_from_slice(&[8, 0x12, 0x00, 0x50, 0, 0, 0, 0]);
    expected[8..88].copy_from_slice(&hex(include_str!("fixtures/m811_002f_matrix.hex"))[8..88]);
    expected[8 + 12..8 + 16].copy_from_slice(&[0x21, 0, 0x04, 0]);
    // wired: 80 bytes, no 0xA5 marker, zero tail
    assert_eq!(writes[0], expected);
}

/// Simulates the mouse changing its own state (DPI+ and the RGB-switch key) after the
/// config was read by overriding B3 and the mode byte in general-block replies.
struct SelfChanging {
    inner: SimulatedM811,
    b3: u8,
    mode: u8,
}
impl DeviceSim for SelfChanging {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        self.inner.on_set_feature(data)
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        let n = self.inner.on_get_feature(buf)?;
        if buf[0] == 8 && buf[1] == 0x21 {
            buf[8 + 3] = self.b3;
            buf[8 + 0x3d] = self.mode;
        }
        Ok(n)
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.inner.next_input(buf)
    }
}

/// Behaves like the plain simulator until `active` is set, then overrides B3 / mode.
struct Late(SelfChanging, std::sync::Arc<std::sync::atomic::AtomicBool>);
impl DeviceSim for Late {
    fn on_set_feature(&mut self, d: &[u8]) -> Result<(), HalError> {
        self.0.on_set_feature(d)
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        if self.1.load(std::sync::atomic::Ordering::SeqCst) {
            self.0.on_get_feature(buf)
        } else {
            self.0.inner.on_get_feature(buf)
        }
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.next_input(buf)
    }
}

#[test]
fn unrelated_apply_does_not_revert_device_side_changes() {
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let sim = Late(
        SelfChanging {
            inner: SimulatedM811::dongle(),
            b3: 0x25,
            mode: 2,
        },
        flag.clone(),
    );
    let (mut d, log) = driver_with(Box::new(sim), 0x2f);
    let mut cfg = d.read_config().unwrap();
    assert_eq!(cfg.dpi.current, 0);
    // The mouse now reports stage 3 and mode 2 (DPI+ pressed, RGB-switch key used).
    flag.store(true, std::sync::atomic::Ordering::SeqCst);
    cfg.polling_rate = PollingRate::Hz1000;
    log.lock().unwrap().clear();
    d.write_config(&cfg).unwrap();
    let frame = outs(&log)
        .into_iter()
        .find(|f| f[0] == 8 && f[1] == 0x21)
        .expect("general write");
    assert_eq!(
        frame[8 + 3],
        0x25,
        "device-side DPI stage must be preserved"
    );
    assert_eq!(frame[8 + 0x3d], 2, "device-side LED mode must be preserved");
    assert_eq!(
        frame[8 + 2] & 0x0f,
        4,
        "the requested rate change is applied"
    );
}

#[test]
fn lighting_effect_gate() {
    let (mut d, log) = driver(0x2f);
    let base = d.read_config().unwrap();
    // Modes 4/8/9 render nothing and 6 does not work: never selectable.
    for e in [
        LightingEffect::ColorfulTail,
        LightingEffect::StarsTwinkle,
        LightingEffect::Wave,
        LightingEffect::ColorfulSteady,
    ] {
        let mut cfg = base.clone();
        cfg.lighting.effect = e;
        log.lock().unwrap().clear();
        assert!(
            matches!(d.write_config(&cfg), Err(HalError::Unsupported(_))),
            "{e:?}"
        );
        assert!(outs(&log).iter().all(|f| f[0] == 5), "no data frames");
    }
    // Verified effects (0,1,2,3,5,7) are allowed without the flag.
    for e in [
        LightingEffect::Breathing,
        LightingEffect::Neon,
        LightingEffect::Flicker,
        LightingEffect::Steady,
        LightingEffect::Off,
        LightingEffect::ColorfulStreaming,
    ] {
        let mut cfg = d.read_config().unwrap();
        cfg.lighting.effect = e;
        d.write_config(&cfg).unwrap();
        assert_eq!(d.read_config().unwrap().lighting.effect, e);
    }
    // The experimental flag does not unlock any of them (6 does not work on hardware).
    d.set_experimental(true);
    for e in [LightingEffect::ColorfulSteady, LightingEffect::Wave] {
        let mut cfg = d.read_config().unwrap();
        cfg.lighting.effect = e;
        assert!(
            matches!(d.write_config(&cfg), Err(HalError::Unsupported(_))),
            "{e:?}"
        );
    }
}

#[test]
fn macro_button_binding_needs_experimental() {
    let (mut d, log) = driver(0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.buttons[8] = ButtonAction::Macro {
        slot: 0,
        repeat: MacroRepeat::Times(1),
    };
    log.lock().unwrap().clear();
    assert!(matches!(
        d.write_config(&cfg),
        Err(HalError::Unsupported(_))
    ));
    assert!(outs(&log).iter().all(|f| f[0] == 5));
}

/// Fails (garbage) reads of macro slots, as an unreadable on-device macro would.
struct BadMacroRead(SimulatedM811);
impl DeviceSim for BadMacroRead {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        self.0.on_set_feature(data)
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        let n = self.0.on_get_feature(buf)?;
        if buf[0] == 8 && buf[1] == 0x31 {
            buf[9] = 0xff; // implausible event count
            buf[10] = 0xff;
        }
        Ok(n)
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.next_input(buf)
    }
}

#[test]
fn macro_write_refused_when_slot_unreadable() {
    let (mut d, log) = driver_with(Box::new(BadMacroRead(SimulatedM811::dongle())), 0x2f);
    d.set_experimental(true);
    let mut cfg = d.read_config().unwrap();
    assert!(cfg.macros.is_empty(), "unreadable slots read back as empty");
    cfg.macros.push(Macro {
        name: "Macro 1".into(),
        events: vec![MacroEvent::KeyDown(4), MacroEvent::KeyUp(4)],
    });
    log.lock().unwrap().clear();
    assert!(matches!(
        d.write_config(&cfg),
        Err(HalError::Unsupported(_))
    ));
    assert!(outs(&log).iter().all(|f| f[0] == 5), "nothing written");
}

#[test]
fn y_out_of_range_does_not_block_button_edit() {
    struct BadY(SimulatedM811);
    impl DeviceSim for BadY {
        fn on_set_feature(&mut self, d: &[u8]) -> Result<(), HalError> {
            self.0.on_set_feature(d)
        }
        fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
            let n = self.0.on_get_feature(buf)?;
            if buf[0] == 8 && buf[1] == 0x21 {
                buf[8 + 2] |= 0x80;
                buf[8 + 21] = 0xff;
                buf[8 + 22] = 0xff;
            }
            Ok(n)
        }
        fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
            self.0.next_input(buf)
        }
    }
    let (mut d, log) = driver_with(Box::new(BadY(SimulatedM811::dongle())), 0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.buttons[3] = ButtonAction::Key {
        modifiers: Modifiers(0),
        keys: [0x04, 0],
    };
    log.lock().unwrap().clear();
    d.write_config(&cfg).unwrap();
    assert!(outs(&log).iter().any(|f| f[0] == 8 && f[1] == 0x22));
}

/// Reports data[0] of macro read replies as 0 (the vendor app drops it, so hardware may
/// not echo the index there).
struct NoMacroIdxEcho(SimulatedM811);
impl DeviceSim for NoMacroIdxEcho {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        self.0.on_set_feature(data)
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        let n = self.0.on_get_feature(buf)?;
        if buf[0] == 8 && buf[1] == 0x31 {
            buf[8] = 0;
        }
        Ok(n)
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.next_input(buf)
    }
}

#[test]
fn macro_verification_ignores_data0() {
    let (mut d, _) = driver_with(Box::new(NoMacroIdxEcho(SimulatedM811::dongle())), 0x2f);
    d.set_experimental(true);
    let mut cfg = d.read_config().unwrap();
    cfg.macros.push(Macro {
        name: "Macro 1".into(),
        events: vec![MacroEvent::KeyDown(4), MacroEvent::KeyUp(4)],
    });
    d.write_config(&cfg).unwrap();
}

#[test]
fn media_key_matrix_write_exact_frame() {
    let (mut d, log) = driver(0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.buttons[15] = ButtonAction::Media(MediaKey::VolumeDown);
    log.lock().unwrap().clear();
    d.write_config(&cfg).unwrap();
    let writes: Vec<_> = outs(&log).into_iter().filter(|f| f[0] == 8).collect();
    assert_eq!(writes.len(), 1);
    let mut expected = vec![0u8; 520];
    expected[..8].copy_from_slice(&[8, 0x22, 0x00, 0x50, 0, 0, 0, 0]);
    expected[8..88].copy_from_slice(&hex(include_str!("fixtures/m811_002f_matrix.hex"))[8..88]);
    expected[8 + 60..8 + 64].copy_from_slice(&[0x21, 0x00, 0xEE, 0x00]);
    expected[8 + 80] = 0xA5;
    assert_eq!(writes[0], expected);
    assert_eq!(
        d.read_config().unwrap().buttons[15],
        ButtonAction::Media(MediaKey::VolumeDown)
    );
}

#[test]
fn steady_orange_general_write_exact_frame() {
    let (mut d, log) = driver(0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.lighting.effect = LightingEffect::Steady;
    let p = cfg
        .lighting
        .params
        .get_mut(&LightingEffect::Steady)
        .unwrap();
    p.brightness = 2;
    p.colors = vec![Rgb::new(0xff, 0x80, 0x00)];
    log.lock().unwrap().clear();
    d.write_config(&cfg).unwrap();
    let writes: Vec<_> = outs(&log).into_iter().filter(|f| f[0] == 8).collect();
    assert_eq!(writes.len(), 1);
    let mut payload = hex(include_str!("fixtures/m811_002f_general.hex"))[8..].to_vec();
    payload[0x3d] = 2;
    payload[0x40] = 0x20; // brightness 2, list entry 0
    payload[0x5e..0x61].copy_from_slice(&[0xff, 0x80, 0x00]);
    payload[0x90] = 0xA5;
    let mut expected = vec![0u8; 520];
    expected[..8].copy_from_slice(&[0x08, 0x21, 0x00, 0x92, 0, 0, 0, 0]);
    expected[8..8 + 146].copy_from_slice(&payload);
    assert_eq!(writes[0], expected);
}

#[test]
fn unchanged_custom_steady_writes_nothing() {
    let (mut d, log) = driver(0x2f);
    let mut cfg = d.read_config().unwrap();
    cfg.lighting.effect = LightingEffect::Steady;
    cfg.lighting
        .params
        .get_mut(&LightingEffect::Steady)
        .unwrap()
        .colors = vec![Rgb::new(0xff, 0x28, 0x6e)];
    d.write_config(&cfg).unwrap();
    let back = d.read_config().unwrap();
    assert_eq!(back.lighting, cfg.lighting);
    log.lock().unwrap().clear();
    d.write_config(&back).unwrap();
    assert!(
        outs(&log).iter().all(|f| f[0] == 5),
        "no report-8 frames expected"
    );
}

#[test]
fn mode_switch_slot_is_never_written() {
    for with_base in [true, false] {
        let (mut d, mut log) = driver(0x2f);
        let device = d.read_config().unwrap();
        if !with_base {
            (d, log) = driver(0x2f);
        }
        let mut cfg = device.clone();
        cfg.buttons[7] = ButtonAction::Disabled;
        d.write_config(&cfg).unwrap();
        assert!(
            outs(&log).iter().all(|f| f[0] != 8),
            "with_base {with_base}: a data write was sent"
        );
        cfg.buttons[8] = ButtonAction::Disabled;
        d.write_config(&cfg).unwrap();
        let back = d.read_config().unwrap();
        assert_eq!(back.buttons[7], device.buttons[7], "with_base {with_base}");
        assert_eq!(back.buttons[8], ButtonAction::Disabled);
    }
}

#[test]
fn lossy_macro_can_be_edited_again_without_a_reread() {
    let (mut d, _) = driver(0x2f);
    d.set_experimental(true);
    let mut cfg = d.read_config().unwrap();
    // 256 ms reads back from the device as 257.
    cfg.macros.push(Macro {
        name: "Macro 1".into(),
        events: vec![
            MacroEvent::KeyDown(4),
            MacroEvent::Delay(256),
            MacroEvent::KeyUp(4),
        ],
    });
    d.write_config(&cfg).unwrap();
    cfg.macros[0].events[1] = MacroEvent::Delay(40);
    d.write_config(&cfg).unwrap();
    assert_eq!(d.read_config().unwrap().macros, cfg.macros);
}

/// Silently drops dongle matrix writes while the flag is set.
struct DropMatrix(SimulatedM811, std::sync::Arc<std::sync::atomic::AtomicBool>);
impl DeviceSim for DropMatrix {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        if self.1.load(std::sync::atomic::Ordering::SeqCst) && data[..2] == [8, 0x22] {
            return Ok(());
        }
        self.0.on_set_feature(data)
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        self.0.on_get_feature(buf)
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.next_input(buf)
    }
}

#[test]
fn reverting_a_field_after_a_partial_failure_writes_it_back() {
    let drop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    let sim = DropMatrix(SimulatedM811::dongle(), drop.clone());
    let (mut d, _) = driver_with(Box::new(sim), 0x2f);
    let orig = d.read_config().unwrap();
    let mut cfg = orig.clone();
    cfg.polling_rate = PollingRate::Hz1000;
    cfg.buttons[8] = ButtonAction::Disabled;
    // The general block lands, the matrix write does not.
    assert!(matches!(d.write_config(&cfg), Err(HalError::Protocol(_))));
    drop.store(false, std::sync::atomic::Ordering::SeqCst);
    cfg.polling_rate = orig.polling_rate;
    d.write_config(&cfg).unwrap();
    assert_eq!(d.read_config().unwrap(), cfg);
}

/// The device vanishes on the first macro read.
struct GoneAtMacros(SimulatedM811);
impl DeviceSim for GoneAtMacros {
    fn on_set_feature(&mut self, data: &[u8]) -> Result<(), HalError> {
        if data[..2] == [5, 0x31] {
            return Err(HalError::Disconnected);
        }
        self.0.on_set_feature(data)
    }
    fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
        self.0.on_get_feature(buf)
    }
    fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
        self.0.next_input(buf)
    }
}

#[test]
fn disconnect_during_macro_reads_is_an_error() {
    let (mut d, _) = driver_with(Box::new(GoneAtMacros(SimulatedM811::dongle())), 0x2f);
    d.set_experimental(true);
    assert!(matches!(d.read_config(), Err(HalError::Disconnected)));
}

#[test]
fn identity_is_read_once() {
    let (mut d, log) = driver(0x2f);
    let first = d.read_status().unwrap();
    let second = d.read_status().unwrap();
    assert_eq!(first.firmware_id, second.firmware_id);
    assert_eq!(second.firmware_id.as_deref(), Some("2911"));
    assert_eq!(outs(&log).iter().filter(|f| f[1] == 0x01).count(), 1);
}
