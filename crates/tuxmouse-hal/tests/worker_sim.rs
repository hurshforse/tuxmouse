//! Worker end-to-end tests in simulate mode (no udev, no hardware).

use std::time::{Duration, Instant};
use tuxmouse_core::model::*;
use tuxmouse_hal::worker::{
    Command, Event, WorkerHandle, WorkerOptions, friendly_error, spawn, spawn_with_sim,
};
use tuxmouse_hal::{HalError, SimulatedM811};

fn next(h: &WorkerHandle) -> Event {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        match h.events.try_recv() {
            Ok(e) => return e,
            Err(async_channel::TryRecvError::Empty) => {
                assert!(Instant::now() < end, "timed out waiting for an event");
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(e) => panic!("event channel closed: {e}"),
        }
    }
}

/// Next event that is neither Busy nor ActiveStage.
fn next_nb(h: &WorkerHandle) -> Event {
    loop {
        match next(h) {
            Event::Busy(_) | Event::ActiveStage { .. } => continue,
            e => return e,
        }
    }
}

fn expect_config(h: &WorkerHandle) -> DeviceConfig {
    match next_nb(h) {
        Event::Config(c) => *c,
        e => panic!("expected Config, got {e:?}"),
    }
}

fn start() -> (WorkerHandle, DeviceConfig) {
    let h = spawn(WorkerOptions {
        simulate: true,
        experimental: false,
    })
    .unwrap();
    match next_nb(&h) {
        Event::Connected {
            model,
            connection,
            simulated,
            ..
        } => {
            assert_eq!(model.id, "redragon-m811-rgb-pro");
            assert_eq!(connection, ConnectionMode::Wireless);
            assert!(simulated);
        }
        e => panic!("expected Connected, got {e:?}"),
    }
    let cfg = expect_config(&h);
    match next_nb(&h) {
        Event::Status(s) => {
            assert!(s.online);
            assert_eq!(s.battery_percent, Some(32));
        }
        e => panic!("expected Status, got {e:?}"),
    }
    assert!(matches!(next(&h), Event::Busy(false)));
    assert!(matches!(next(&h), Event::ActiveStage { current } if current == cfg.dpi.current));
    (h, cfg)
}

#[test]
fn connect_apply_refresh_reset() {
    let (h, orig) = start();
    let mut cfg = orig.clone();
    cfg.dpi.stages[0].x = 1600;
    cfg.dpi.stages[0].y = 1600;
    cfg.lighting.effect = LightingEffect::Breathing;
    cfg.lighting
        .params
        .get_mut(&LightingEffect::Breathing)
        .unwrap()
        .speed = 4;
    cfg.buttons[4] = ButtonAction::Key {
        modifiers: Modifiers(Modifiers::LCTRL),
        keys: [0x06, 0],
    };
    h.commands
        .send_blocking(Command::Apply(Box::new(cfg.clone())))
        .unwrap();
    assert!(matches!(next_nb(&h), Event::Applied));

    h.commands.send_blocking(Command::Refresh).unwrap();
    assert_eq!(expect_config(&h), cfg);
    assert!(matches!(next_nb(&h), Event::Status(_)));

    h.commands.send_blocking(Command::FactoryReset).unwrap();
    assert_eq!(expect_config(&h), orig);
    assert!(matches!(next_nb(&h), Event::Applied));

    h.commands.send_blocking(Command::PollStatus).unwrap();
    assert!(matches!(next_nb(&h), Event::Status(_)));
    h.commands.send_blocking(Command::Shutdown).unwrap();
    // channel closes after the worker exits
    let end = Instant::now() + Duration::from_secs(5);
    while !h.events.is_closed() {
        assert!(Instant::now() < end, "worker did not exit");
        let _ = h.events.try_recv();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn busy_brackets_transfers() {
    let (h, cfg) = start();
    h.commands
        .send_blocking(Command::Apply(Box::new(cfg)))
        .unwrap();
    assert!(matches!(next(&h), Event::Busy(true)));
    assert!(matches!(next(&h), Event::Applied));
    assert!(matches!(next(&h), Event::Busy(false)));
}

#[test]
fn invalid_apply_reports_friendly_error() {
    let (h, mut cfg) = start();
    cfg.dpi.stages[0].x = 1001;
    h.commands
        .send_blocking(Command::Apply(Box::new(cfg)))
        .unwrap();
    match next_nb(&h) {
        Event::Error(m) => assert!(m.contains("Invalid setting"), "{m}"),
        e => panic!("expected Error, got {e:?}"),
    }
}

#[test]
fn offline_then_back_online() {
    let sim = SimulatedM811::dongle();
    let ctl = sim.handle();
    let h = spawn_with_sim(
        WorkerOptions {
            simulate: true,
            experimental: false,
        },
        sim,
    )
    .unwrap();
    assert!(matches!(next_nb(&h), Event::Connected { .. }));
    let cfg = expect_config(&h);
    assert!(matches!(next_nb(&h), Event::Status(_)));

    ctl.update(|c| c.online = false);
    h.commands.send_blocking(Command::PollStatus).unwrap();
    assert!(matches!(next_nb(&h), Event::Offline));
    assert!(matches!(next_nb(&h), Event::Status(s) if !s.online));

    h.commands
        .send_blocking(Command::Apply(Box::new(cfg.clone())))
        .unwrap();
    assert!(matches!(next_nb(&h), Event::Error(_)));

    // Still asleep: PollStatus retries the refresh and reports Offline again.
    h.commands.send_blocking(Command::PollStatus).unwrap();
    assert!(matches!(next_nb(&h), Event::Offline));
    assert!(matches!(next_nb(&h), Event::Status(_)));

    ctl.update(|c| c.online = true);
    h.commands.send_blocking(Command::PollStatus).unwrap();
    assert_eq!(expect_config(&h), cfg);
    assert!(matches!(next_nb(&h), Event::Status(s) if s.online));
    h.commands.send_blocking(Command::Shutdown).unwrap();
}

#[test]
fn dropping_handle_stops_worker() {
    let (h, _) = start();
    let events = h.events.clone();
    drop(h);
    let end = Instant::now() + Duration::from_secs(5);
    while !events.is_closed() {
        assert!(
            Instant::now() < end,
            "worker did not exit after handle drop"
        );
        let _ = events.try_recv();
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn friendly_errors() {
    let e = HalError::PermissionDenied {
        path: "/dev/hidraw3".into(),
    };
    let m = friendly_error(&e);
    assert!(m.contains("/dev/hidraw3"));
    assert!(m.contains("/usr/lib/udev/rules.d/70-tuxmouse.rules"));
    assert!(m.contains("sudo udevadm trigger --subsystem-match=hidraw --action=change"));
    assert!(m.contains("scripts/install-udev.sh"));
    assert!(friendly_error(&HalError::Timeout).contains("wake"));
    let m = friendly_error(&HalError::Protocol("bad frame".into()));
    assert!(
        m.contains("bad frame") && !m.contains("Nothing was changed"),
        "{m}"
    );
}

/// Next event that is not Busy (ActiveStage included).
fn next_nbusy(h: &WorkerHandle) -> Event {
    loop {
        match next(h) {
            Event::Busy(_) => continue,
            e => return e,
        }
    }
}

fn assert_quiet(h: &WorkerHandle) {
    std::thread::sleep(Duration::from_millis(100));
    if let Ok(e) = h.events.try_recv() {
        panic!("unexpected event {e:?}");
    }
}

fn start_with_sim() -> (WorkerHandle, DeviceConfig, tuxmouse_hal::SimHandle) {
    let sim = SimulatedM811::dongle();
    let ctl = sim.handle();
    let h = spawn_with_sim(
        WorkerOptions {
            simulate: true,
            experimental: false,
        },
        sim,
    )
    .unwrap();
    assert!(matches!(next_nb(&h), Event::Connected { .. }));
    let cfg = expect_config(&h);
    assert!(matches!(next_nb(&h), Event::Status(_)));
    assert!(matches!(next(&h), Event::Busy(false)));
    assert!(matches!(next(&h), Event::ActiveStage { current } if current == cfg.dpi.current));
    (h, cfg, ctl)
}

#[test]
fn poll_stage_emits_once_per_change_and_never_config() {
    let (h, cfg, ctl) = start_with_sim();
    let n = cfg.dpi.stages.len();
    assert!(n >= 2);
    // Unchanged: silent.
    h.commands.send_blocking(Command::PollStage).unwrap();
    assert_quiet(&h);
    // Device-side change: exactly one ActiveStage, no Config/Busy.
    let new = (cfg.dpi.current + 1) % n;
    ctl.set_active_stage(new);
    h.commands.send_blocking(Command::PollStage).unwrap();
    assert!(matches!(next(&h), Event::ActiveStage { current } if current == new));
    h.commands.send_blocking(Command::PollStage).unwrap();
    assert_quiet(&h);
    // Out-of-range requests are ignored by the simulated mouse.
    ctl.set_active_stage(n + 3);
    h.commands.send_blocking(Command::PollStage).unwrap();
    assert_quiet(&h);
    // Offline: skipped silently.
    ctl.set_active_stage(cfg.dpi.current);
    ctl.update(|c| c.online = false);
    h.commands.send_blocking(Command::PollStage).unwrap();
    assert_quiet(&h);
    h.commands.send_blocking(Command::Shutdown).unwrap();
}

#[test]
fn apply_after_device_stage_change_keeps_device_stage() {
    let (h, cfg, ctl) = start_with_sim();
    let n = cfg.dpi.stages.len();
    let new = (cfg.dpi.current + 1) % n;
    ctl.set_active_stage(new);
    h.commands.send_blocking(Command::PollStage).unwrap();
    assert!(matches!(next(&h), Event::ActiveStage { current } if current == new));

    // 1. Apply that does not touch DPI (the GUI adopts ActiveStage into its working config).
    let mut edit = cfg.clone();
    edit.dpi.current = new;
    edit.lighting.effect = LightingEffect::Breathing;
    h.commands
        .send_blocking(Command::Apply(Box::new(edit.clone())))
        .unwrap();
    assert!(matches!(next_nbusy(&h), Event::Applied));
    h.commands.send_blocking(Command::Refresh).unwrap();
    let back = expect_config(&h);
    assert_eq!(back.dpi.current, new, "Apply reverted the device stage");
    assert_eq!(back.lighting.effect, LightingEffect::Breathing);
    while !matches!(next(&h), Event::ActiveStage { .. }) {}

    // 2. Apply that edits a stage's DPI (config adopted the new stage, as the GUI does).
    let mut edit = back.clone();
    edit.dpi.stages[0].x = 1600;
    edit.dpi.stages[0].y = 1600;
    let newer = (new + 1) % n;
    ctl.set_active_stage(newer);
    h.commands.send_blocking(Command::PollStage).unwrap();
    assert!(matches!(next(&h), Event::ActiveStage { current } if current == newer));
    edit.dpi.current = newer;
    h.commands
        .send_blocking(Command::Apply(Box::new(edit)))
        .unwrap();
    assert!(matches!(next_nbusy(&h), Event::Applied));
    h.commands.send_blocking(Command::Refresh).unwrap();
    let back2 = expect_config(&h);
    assert_eq!(back2.dpi.stages[0].x, 1600);
    assert_eq!(
        back2.dpi.current, newer,
        "DPI edit reverted the device stage"
    );
    h.commands.send_blocking(Command::Shutdown).unwrap();
}
