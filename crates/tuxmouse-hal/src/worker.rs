//! Device worker thread: the only API the GUI uses. See docs/ARCHITECTURE.md.
//!
//! CONTRACT (stable): the types and `spawn` signature below must not change.

use crate::discovery::{HidNodeInfo, SupportedId, discover, pick_config_interface};
use crate::drivers::{MouseDriver, registry};
use crate::hotplug::{HotplugEvent, HotplugMonitor};
use crate::sim::SimulatedM811;
use crate::transport::mock::MockTransport;
use crate::{HalError, HidrawTransport, Transport};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError, mpsc};
use std::time::Duration;
use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::model::{ConnectionMode, DeviceConfig, DeviceStatus};

#[derive(Debug, Clone)]
pub enum Command {
    /// Re-read config + status.
    Refresh,
    /// Read-modify-write everything that changed.
    Apply(Box<DeviceConfig>),
    /// Restore factory defaults (only after explicit user confirmation).
    FactoryReset,
    /// Battery / link status.
    PollStatus,
    /// Cheap check of the active DPI stage (one general-block read, ~20 ms). Answered with
    /// [`Event::ActiveStage`] only when it differs from the last known stage; never emits
    /// `Config`/`Busy`. Silently ignored when disconnected/offline. The GUI sends it on a
    /// timer while its window is visible (the dongle sends no notification for DPI changes).
    PollStage,
    Shutdown,
}

#[derive(Debug, Clone)]
pub enum Event {
    Connected {
        model: &'static ModelInfo,
        connection: ConnectionMode,
        devnode: PathBuf,
        simulated: bool,
    },
    Disconnected,
    /// Receiver present but the mouse is asleep / switched off.
    Offline,
    Config(Box<DeviceConfig>),
    Status(DeviceStatus),
    Busy(bool),
    /// The device's active DPI stage (0-based index into `DpiSettings.stages`). Emitted once
    /// after each connect/refresh and then whenever it changes on the device. The GUI should
    /// adopt it into its working config's `dpi.current`.
    ActiveStage {
        current: usize,
    },
    Applied,
    /// Human-readable, includes remediation hints.
    Error(String),
}

#[derive(Debug, Clone, Default)]
pub struct WorkerOptions {
    /// Use the in-memory simulated M811 instead of hardware
    /// (also enabled by env `TUXMOUSE_SIMULATE=1`).
    pub simulate: bool,
    /// Allow writes whose wire format is not yet hardware-verified
    /// (e.g. onboard macros). Off by default; the GUI exposes it as an opt-in.
    pub experimental: bool,
}

pub struct WorkerHandle {
    pub commands: async_channel::Sender<Command>,
    pub events: async_channel::Receiver<Event>,
}

/// Held by a real-hardware worker thread for its whole life. A restarted worker (the GUI
/// does this) would otherwise open the same node while the old one is still mid-write.
static HARDWARE: Mutex<()> = Mutex::new(());

/// Remediation text for missing hidraw permissions.
pub const UDEV_HINT: &str = "The tuxmouse package installs /usr/lib/udev/rules.d/70-tuxmouse.rules. Replug the mouse or run: sudo udevadm trigger --subsystem-match=hidraw --action=change\n  From a source checkout, run scripts/install-udev.sh instead.";

/// Re-applies the installed udev rule to the hidraw nodes already present.
pub const UDEV_TRIGGER_CMD: &str = "sudo udevadm trigger --subsystem-match=hidraw --action=change";
/// Installs the rule from a source checkout (run in the checkout).
pub const UDEV_SOURCE_INSTALL_CMD: &str = "scripts/install-udev.sh";
/// Where the rule lives: the package's location, then the local one used
/// by `scripts/install-udev.sh`.
pub const UDEV_RULE_PATHS: [&str; 2] = [
    "/usr/lib/udev/rules.d/70-tuxmouse.rules",
    "/etc/udev/rules.d/70-tuxmouse.rules",
];

/// Whether the TuxMouse udev rule is installed on this system.
pub fn udev_rule_installed() -> bool {
    UDEV_RULE_PATHS
        .iter()
        .any(|p| std::path::Path::new(p).is_file())
}

/// Human-readable message (with remediation hints) for a HAL error.
pub fn friendly_error(e: &HalError) -> String {
    match e {
        HalError::PermissionDenied { path } => format!(
            "Permission denied opening {}. The TuxMouse udev rule is missing or not active yet.\n  {UDEV_HINT}",
            path.display()
        ),
        HalError::NotFound => "The mouse was not found. Is the receiver plugged in?".into(),
        HalError::Disconnected => "The mouse was disconnected.".into(),
        HalError::Timeout => "The mouse did not respond. If it is wireless, wake it by moving it or pressing a button, then try again.".into(),
        HalError::Io(e) => format!("Communication error: {e}"),
        HalError::Protocol(m) => format!("The mouse sent an unexpected reply ({m})."),
        HalError::Unsupported(m) => format!("Not supported: {m}"),
        HalError::InvalidInput(m) => format!("Invalid setting: {m}"),
    }
}

enum Msg {
    Cmd(Command),
    Hotplug(HotplugEvent),
    CommandsClosed,
}

struct Dev {
    driver: Box<dyn MouseDriver>,
    devnode: PathBuf,
    offline: bool,
    /// The last refresh failed to read the config: `poll_status` retries the whole refresh.
    config_failed: bool,
}

struct Worker {
    events: async_channel::Sender<Event>,
    opts: WorkerOptions,
    simulated: bool,
    dev: Option<Dev>,
    /// Last stage reported via `ActiveStage` (None = unknown, next poll emits).
    last_stage: Option<usize>,
    pending_stage_event: bool,
    /// The device was dropped; make one reconnect attempt after the current message.
    reconnect: bool,
    gone: bool,
}

fn supported_ids() -> Vec<SupportedId> {
    registry()
        .iter()
        .flat_map(|(m, _)| {
            m.products.iter().map(|(pid, _)| SupportedId {
                vid: m.vendor_id,
                pid: *pid,
            })
        })
        .collect()
}

fn open_transport(node: &HidNodeInfo) -> Result<Box<dyn Transport>, HalError> {
    let mut attempt = 0;
    loop {
        match HidrawTransport::open(&node.devnode) {
            Ok(t) => {
                // hidrawN can be reused by another device between discovery and open.
                let (_, vid, pid) = t.raw_info()?;
                if (vid, pid) != (node.vid, node.pid) {
                    return Err(HalError::NotFound);
                }
                return Ok(Box::new(t));
            }
            // The udev ACL may land a moment after the node appears.
            Err(HalError::PermissionDenied { .. }) if attempt < 2 => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(150));
            }
            Err(e) => return Err(e),
        }
    }
}

impl Worker {
    fn emit(&mut self, ev: Event) {
        if self.events.send_blocking(ev).is_err() {
            self.gone = true;
        }
    }

    fn call<T>(
        &mut self,
        f: impl FnOnce(&mut dyn MouseDriver) -> Result<T, HalError>,
    ) -> Option<Result<T, HalError>> {
        self.dev.as_mut().map(|d| f(d.driver.as_mut()))
    }

    fn build_driver(
        &self,
        vid: u16,
        pid: u16,
        transport: Box<dyn Transport>,
    ) -> Result<Box<dyn MouseDriver>, HalError> {
        let (_, ctor) = registry()
            .iter()
            .find(|(m, _)| m.vendor_id == vid && m.connection_for(pid).is_some())
            .ok_or_else(|| HalError::Unsupported(format!("no driver for {vid:04x}:{pid:04x}")))?;
        let mut d = ctor(transport, pid)?;
        d.set_experimental(self.opts.experimental);
        if self.simulated {
            d.set_fast_timing(true);
        }
        Ok(d)
    }

    fn attach(&mut self, driver: Box<dyn MouseDriver>, devnode: PathBuf) {
        let ev = Event::Connected {
            model: driver.model(),
            connection: driver.connection(),
            devnode: devnode.clone(),
            simulated: self.simulated,
        };
        self.last_stage = None;
        self.dev = Some(Dev {
            driver,
            devnode,
            offline: false,
            config_failed: false,
        });
        self.emit(ev);
        self.refresh(false);
    }

    fn connect_node(&mut self, node: &HidNodeInfo) {
        let res = open_transport(node).and_then(|t| self.build_driver(node.vid, node.pid, t));
        match res {
            Ok(d) => self.attach(d, node.devnode.clone()),
            Err(e) => self.emit(Event::Error(friendly_error(&e))),
        }
    }

    /// Look for an already-present device. `announce` emits Disconnected when none.
    fn connect_existing(&mut self, announce: bool) {
        match discover(&supported_ids()) {
            Ok(nodes) => match pick_config_interface(&nodes) {
                Some(n) => {
                    let n = n.clone();
                    self.connect_node(&n);
                }
                None if announce => self.emit(Event::Disconnected),
                None => {}
            },
            Err(e) => self.emit(Event::Error(friendly_error(&e))),
        }
    }

    /// Never reconnects itself: a node that still enumerates but fails reads would
    /// recurse (connect, refresh, fail, drop, ...). See `reconnect_once`.
    fn drop_device(&mut self) {
        self.dev = None;
        self.emit(Event::Disconnected);
        self.reconnect = !self.simulated;
    }

    /// Makes at most one `connect` attempt for a dropped device. If that attempt
    /// disconnects too, wait for a hotplug `Added` or a `Refresh` command.
    fn reconnect_once(&mut self, connect: impl FnOnce(&mut Self)) {
        if std::mem::take(&mut self.reconnect) && !self.gone {
            connect(self);
            self.reconnect = false;
        }
    }

    fn fail(&mut self, e: HalError) {
        if matches!(e, HalError::Disconnected) {
            self.drop_device();
        } else {
            self.emit(Event::Error(friendly_error(&e)));
        }
    }

    /// Re-read status + config (with Busy bracket). A failure is reported the first time
    /// only, unless `user_asked`.
    fn refresh(&mut self, user_asked: bool) {
        if self.dev.is_none() {
            return;
        }
        self.emit(Event::Busy(true));
        self.refresh_inner(user_asked);
        self.emit(Event::Busy(false));
        self.flush_stage_event();
    }

    /// Announced after the Busy bracket so the Config/Status/Busy sequence is unchanged.
    fn flush_stage_event(&mut self) {
        if std::mem::take(&mut self.pending_stage_event) {
            if let Some(cur) = self.last_stage {
                self.emit(Event::ActiveStage { current: cur });
            }
        }
    }

    fn refresh_inner(&mut self, user_asked: bool) {
        let status = match self.call(|d| d.read_status()) {
            Some(Ok(s)) => s,
            Some(Err(e)) => return self.refresh_failed(e, user_asked),
            None => return,
        };
        if !status.online {
            if let Some(d) = self.dev.as_mut() {
                d.offline = true;
            }
            self.emit(Event::Offline);
            self.emit(Event::Status(status));
            return;
        }
        if let Some(d) = self.dev.as_mut() {
            d.offline = false;
        }
        match self.call(|d| d.read_config()) {
            Some(Ok(cfg)) => {
                let cur = cfg.dpi.current;
                self.config_read();
                self.emit(Event::Config(Box::new(cfg)));
                self.emit(Event::Status(status));
                self.last_stage = Some(cur);
                self.pending_stage_event = true;
            }
            Some(Err(e)) => {
                self.refresh_failed(e, user_asked);
                // Polls retry the refresh from here on, so keep the status coming.
                if self.dev.is_some() {
                    self.emit(Event::Status(status));
                }
            }
            None => {}
        }
    }

    fn refresh_failed(&mut self, e: HalError, user_asked: bool) {
        if matches!(e, HalError::Disconnected) {
            return self.drop_device();
        }
        let repeat = self
            .dev
            .as_mut()
            .is_some_and(|d| std::mem::replace(&mut d.config_failed, true));
        if repeat && !user_asked {
            log::debug!("refresh still failing: {e}");
        } else {
            self.emit(Event::Error(friendly_error(&e)));
        }
    }

    fn config_read(&mut self) {
        if let Some(d) = self.dev.as_mut() {
            d.config_failed = false;
        }
    }

    fn poll_status(&mut self) {
        let Some(dev) = self.dev.as_ref() else { return };
        if dev.offline || dev.config_failed {
            // Mouse was asleep or the config is still unread: retry the full refresh now.
            return self.refresh(false);
        }
        match self.call(|d| d.read_status()) {
            Some(Ok(st)) => {
                if !st.online {
                    if let Some(d) = self.dev.as_mut() {
                        d.offline = true;
                    }
                    self.emit(Event::Offline);
                }
                self.emit(Event::Status(st));
            }
            Some(Err(e)) => self.fail(e),
            None => {}
        }
    }

    fn poll_stage(&mut self) {
        // TODO(findings 13.5): if an input report 7 with type 0x10/0x11 is ever observed it
        // is a stage change; handling it needs a reader on the input endpoint, which this
        // command-driven loop deliberately lacks (no busy reader), so polling it is.
        match self.dev.as_ref() {
            Some(d) if !d.offline => {}
            _ => return,
        }
        match self.call(|d| d.read_active_stage()) {
            Some(Ok(cur)) => {
                if self.last_stage != Some(cur) {
                    self.last_stage = Some(cur);
                    self.emit(Event::ActiveStage { current: cur });
                }
            }
            Some(Err(HalError::Disconnected)) => self.drop_device(),
            // Transient (asleep, timeout, bad frame): stay quiet, the next poll retries.
            Some(Err(e)) => log::debug!("stage poll failed: {e}"),
            None => {}
        }
    }

    fn apply(&mut self, cfg: &DeviceConfig) {
        match self.dev.as_ref() {
            None => return self.emit(Event::Error("No mouse is connected.".into())),
            Some(d) if d.offline => {
                return self.emit(Event::Error(
                    "The mouse is offline (asleep or switched off). Wake it and try again.".into(),
                ));
            }
            _ => {}
        }
        self.emit(Event::Busy(true));
        match self.call(|d| d.write_config(cfg)) {
            Some(Ok(())) => {
                // The merged stage is not reported back; let the next poll re-announce it.
                self.last_stage = None;
                self.emit(Event::Applied)
            }
            Some(Err(e)) => self.fail(e),
            None => {}
        }
        self.emit(Event::Busy(false));
    }

    fn factory_reset(&mut self) {
        match self.dev.as_ref() {
            None => return self.emit(Event::Error("No mouse is connected.".into())),
            Some(d) if d.offline => {
                return self.emit(Event::Error(
                    "The mouse is offline (asleep or switched off). Wake it and try again.".into(),
                ));
            }
            _ => {}
        }
        self.emit(Event::Busy(true));
        let res = self.call(|d| d.factory_reset().and_then(|()| d.read_config()));
        match res {
            Some(Ok(cfg)) => {
                let cur = cfg.dpi.current;
                self.config_read();
                self.emit(Event::Config(Box::new(cfg)));
                self.last_stage = Some(cur);
                self.pending_stage_event = true;
                self.emit(Event::Applied);
            }
            // The reset may have landed: polls re-read until the config is known.
            Some(Err(e)) => self.refresh_failed(e, true),
            None => {}
        }
        self.emit(Event::Busy(false));
        self.flush_stage_event();
    }

    /// Returns false on Shutdown.
    fn handle_command(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::Refresh => {
                if self.dev.is_some() {
                    self.refresh(true);
                } else if !self.simulated {
                    self.connect_existing(true);
                }
            }
            Command::Apply(cfg) => self.apply(&cfg),
            Command::FactoryReset => self.factory_reset(),
            Command::PollStatus => self.poll_status(),
            Command::PollStage => self.poll_stage(),
            Command::Shutdown => return false,
        }
        true
    }

    fn handle_hotplug(&mut self, ev: HotplugEvent) {
        match ev {
            HotplugEvent::Added(node) => {
                if self.dev.is_none()
                    && pick_config_interface(std::slice::from_ref(&node)).is_some()
                {
                    self.connect_node(&node);
                }
            }
            HotplugEvent::Removed(path) => {
                if self.dev.as_ref().is_some_and(|d| d.devnode == path) {
                    self.drop_device();
                }
            }
        }
    }
}

fn run(
    mut w: Worker,
    rx: mpsc::Receiver<Msg>,
    sim: Option<SimulatedM811>,
    commands_rx: async_channel::Receiver<Command>,
) {
    match sim {
        Some(sim) => {
            let pid = sim.pid();
            let t: Box<dyn Transport> = Box::new(MockTransport::unrecorded(Box::new(sim)));
            match w.build_driver(0x258A, pid, t) {
                Ok(d) => w.attach(d, PathBuf::from("simulated")),
                Err(e) => w.emit(Event::Error(friendly_error(&e))),
            }
        }
        None => w.connect_existing(true),
    }
    w.reconnect_once(|w| w.connect_existing(false));
    while !w.gone {
        match rx.recv() {
            Ok(Msg::Cmd(c)) => {
                if !w.handle_command(c) {
                    break;
                }
            }
            Ok(Msg::Hotplug(h)) => w.handle_hotplug(h),
            Ok(Msg::CommandsClosed) | Err(_) => break,
        }
        w.reconnect_once(|w| w.connect_existing(false));
    }
    commands_rx.close();
}

/// Starts the worker (and hotplug monitor) thread.
pub fn spawn(opts: WorkerOptions) -> Result<WorkerHandle, HalError> {
    let simulate = opts.simulate || std::env::var("TUXMOUSE_SIMULATE").is_ok_and(|v| v == "1");
    if simulate {
        spawn_inner(opts, Some(SimulatedM811::dongle()))
    } else {
        spawn_inner(opts, None)
    }
}

/// Starts a worker over a caller-provided simulator (tests: lets the caller keep a
/// [`crate::sim::SimHandle`] to put the simulated mouse to sleep, change the battery, ...).
pub fn spawn_with_sim(opts: WorkerOptions, sim: SimulatedM811) -> Result<WorkerHandle, HalError> {
    spawn_inner(opts, Some(sim))
}

fn spawn_inner(opts: WorkerOptions, sim: Option<SimulatedM811>) -> Result<WorkerHandle, HalError> {
    let (ctx, crx) = async_channel::unbounded::<Command>();
    let (etx, erx) = async_channel::unbounded::<Event>();
    let (itx, irx) = mpsc::channel::<Msg>();

    // Real mode: the hotplug monitor is created here so setup errors reach the caller.
    let monitor = if sim.is_none() {
        let (htx, hrx) = async_channel::unbounded::<HotplugEvent>();
        let m = HotplugMonitor::spawn(supported_ids(), htx)?;
        let itx2 = itx.clone();
        std::thread::Builder::new()
            .name("tuxmouse-hotplug-fwd".into())
            .spawn(move || {
                while let Ok(ev) = hrx.recv_blocking() {
                    if itx2.send(Msg::Hotplug(ev)).is_err() {
                        break;
                    }
                }
            })
            .map_err(HalError::Io)?;
        Some(m)
    } else {
        None
    };

    let cmd_rx = crx.clone();
    let itx3 = itx.clone();
    std::thread::Builder::new()
        .name("tuxmouse-cmd-fwd".into())
        .spawn(move || {
            while let Ok(c) = cmd_rx.recv_blocking() {
                if itx3.send(Msg::Cmd(c)).is_err() {
                    return;
                }
            }
            let _ = itx3.send(Msg::CommandsClosed);
        })
        .map_err(HalError::Io)?;
    drop(itx);

    let worker = Worker {
        events: etx,
        opts,
        simulated: sim.is_some(),
        dev: None,
        last_stage: None,
        pending_stage_event: false,
        reconnect: false,
        gone: false,
    };
    std::thread::Builder::new()
        .name("tuxmouse-worker".into())
        .spawn(move || {
            // Taken here so `spawn` never blocks. Declared first so it is released last:
            // `run` owns the worker, so its transport is closed before the guard drops.
            let _hardware = sim
                .is_none()
                .then(|| HARDWARE.lock().unwrap_or_else(PoisonError::into_inner));
            let _monitor: Option<HotplugMonitor> = monitor; // dropped (stopped + joined) on exit
            run(worker, irx, sim, crx);
        })
        .map_err(HalError::Io)?;
    Ok(WorkerHandle {
        commands: ctx,
        events: erx,
    })
}

#[cfg(test)]
mod udev_hint_tests {
    use super::*;

    #[test]
    fn hint_uses_the_shared_commands() {
        assert!(UDEV_HINT.contains(UDEV_TRIGGER_CMD));
        assert!(UDEV_HINT.contains(UDEV_SOURCE_INSTALL_CMD));
        assert!(UDEV_HINT.contains(UDEV_RULE_PATHS[0]));
    }
}

#[cfg(test)]
mod reconnect_tests {
    use super::*;
    use crate::transport::mock::DeviceSim;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    /// Enumerates fine, but every transfer says the device is gone.
    struct Gone;
    impl DeviceSim for Gone {
        fn on_set_feature(&mut self, _: &[u8]) -> Result<(), HalError> {
            Err(HalError::Disconnected)
        }
        fn on_get_feature(&mut self, _: &mut [u8]) -> Result<usize, HalError> {
            Err(HalError::Disconnected)
        }
        fn next_input(&mut self, _: &mut [u8]) -> Option<usize> {
            None
        }
    }

    fn attach_gone(w: &mut Worker) {
        let t = Box::new(MockTransport::new(Box::new(Gone)));
        let driver = w.build_driver(0x258A, 0x002F, t).expect("known pid");
        w.attach(driver, PathBuf::from("gone"));
    }

    // Real mode, but only through injected connects: this must never touch hardware.
    #[test]
    fn a_failing_reconnect_is_tried_once() {
        let (events, rx) = async_channel::unbounded();
        let mut w = Worker {
            events,
            opts: WorkerOptions::default(),
            simulated: false,
            dev: None,
            last_stage: None,
            pending_stage_event: false,
            reconnect: false,
            gone: false,
        };
        attach_gone(&mut w);
        let mut attempts = 0;
        for _ in 0..3 {
            w.reconnect_once(|w| {
                attempts += 1;
                attach_gone(w);
            });
        }
        assert_eq!(attempts, 1);
        assert!(w.dev.is_none() && !w.reconnect);

        let seen: Vec<Event> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        let count = |f: fn(&Event) -> bool| seen.iter().filter(|e| f(e)).count();
        assert_eq!(count(|e| matches!(e, Event::Disconnected)), 2);
        assert_eq!(count(|e| matches!(e, Event::Busy(true))), 2);
        assert_eq!(count(|e| matches!(e, Event::Busy(false))), 2);
    }

    /// Which read the faulty simulator breaks while its flag is set.
    #[derive(Clone, Copy, PartialEq)]
    enum Fault {
        /// Corrupts the sensor byte of general reads.
        Config,
        /// Fails the online query.
        Status,
    }

    struct Faulty(SimulatedM811, Fault, Arc<AtomicBool>);
    impl DeviceSim for Faulty {
        fn on_set_feature(&mut self, d: &[u8]) -> Result<(), HalError> {
            if self.1 == Fault::Status && self.2.load(Ordering::SeqCst) && d[..2] == [5, 0x80] {
                return Err(HalError::Protocol("status fault".into()));
            }
            self.0.on_set_feature(d)
        }
        fn on_get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError> {
            let n = self.0.on_get_feature(buf)?;
            if self.1 == Fault::Config
                && self.2.load(Ordering::SeqCst)
                && buf[0] == 8
                && buf[1] == 0x21
            {
                buf[9] = 0x01;
            }
            Ok(n)
        }
        fn next_input(&mut self, buf: &mut [u8]) -> Option<usize> {
            self.0.next_input(buf)
        }
    }

    #[test]
    fn a_failed_refresh_is_retried_by_polls_and_reported_once() {
        for fault in [Fault::Config, Fault::Status] {
            let (events, rx) = async_channel::unbounded();
            let mut w = Worker {
                events,
                opts: WorkerOptions::default(),
                simulated: true,
                dev: None,
                last_stage: None,
                pending_stage_event: false,
                reconnect: false,
                gone: false,
            };
            let bad = Arc::new(AtomicBool::new(true));
            let sim = Faulty(SimulatedM811::dongle(), fault, bad.clone());
            let t = Box::new(MockTransport::new(Box::new(sim)));
            let driver = w.build_driver(0x258A, 0x002F, t).expect("known pid");
            // (errors, configs) since the last call.
            let seen = || {
                let ev: Vec<Event> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
                let errors = ev.iter().filter(|e| matches!(e, Event::Error(_))).count();
                let configs = ev.iter().filter(|e| matches!(e, Event::Config(_))).count();
                (errors, configs)
            };
            w.attach(driver, PathBuf::from("faulty"));
            assert_eq!(seen(), (1, 0));
            w.poll_status();
            assert_eq!(seen(), (0, 0));
            w.handle_command(Command::Refresh);
            assert_eq!(seen(), (1, 0));
            bad.store(false, Ordering::SeqCst);
            w.poll_status();
            assert_eq!(seen(), (0, 1));
            w.poll_status();
            assert_eq!(seen(), (0, 0));
        }
    }

    #[test]
    fn a_failed_read_after_a_factory_reset_is_retried_by_polls() {
        let (events, rx) = async_channel::unbounded();
        let mut w = Worker {
            events,
            opts: WorkerOptions::default(),
            simulated: true,
            dev: None,
            last_stage: None,
            pending_stage_event: false,
            reconnect: false,
            gone: false,
        };
        let bad = Arc::new(AtomicBool::new(false));
        let sim = Faulty(SimulatedM811::dongle(), Fault::Config, bad.clone());
        let t = Box::new(MockTransport::new(Box::new(sim)));
        let driver = w.build_driver(0x258A, 0x002F, t).expect("known pid");
        w.attach(driver, PathBuf::from("faulty"));
        bad.store(true, Ordering::SeqCst);
        while rx.try_recv().is_ok() {}
        w.factory_reset();
        let ev: Vec<Event> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        assert!(ev.iter().any(|e| matches!(e, Event::Error(_))));
        assert!(!ev.iter().any(|e| matches!(e, Event::Config(_))));
        bad.store(false, Ordering::SeqCst);
        w.poll_status();
        let ev: Vec<Event> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
        assert!(ev.iter().any(|e| matches!(e, Event::Config(_))));
    }

    #[test]
    fn simulated_workers_skip_the_hardware_lock() {
        let _held = HARDWARE.lock().unwrap_or_else(PoisonError::into_inner);
        let h = spawn_with_sim(WorkerOptions::default(), SimulatedM811::dongle()).expect("spawn");
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while h.events.is_empty() {
            assert!(std::time::Instant::now() < end, "simulated worker blocked");
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}
