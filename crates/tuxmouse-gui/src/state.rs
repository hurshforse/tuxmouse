//! Application state and the bridge to the device worker (Qt-free).
//!
//! The [`Controller`] keeps two copies of the configuration: `device` (last
//! read from / written to the mouse) and `working` (edited by the pages).
//! Nothing reaches the mouse until [`Controller::apply`]. Worker events go
//! through [`Controller::handle_event`]; what changed is accumulated in
//! [`Changes`] and user-facing messages in the toast queue, both drained by
//! the Qt side after every call.

use crate::describe;
use crate::fake;
use crate::macro_edit;
use crate::settings::{self, GuiSettings, StoredProfile};
use std::path::PathBuf;
use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::model::{ConnectionMode, DeviceConfig, DeviceStatus};
use tuxmouse_hal::worker::{Command, Event};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Link {
    /// Worker not running / no supported device present.
    #[default]
    NoDevice,
    /// Receiver present, mouse asleep or switched off.
    Offline,
    Connected,
}

/// What changed since the last [`Controller::take_changes`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Changes {
    /// Connection state, model or device copy.
    pub device: bool,
    /// The working copy.
    pub working: bool,
    pub status: bool,
    pub busy: bool,
    pub settings: bool,
    pub profiles: bool,
    /// The device's active DPI stage.
    pub stage: bool,
}

impl Changes {
    pub fn any(&self) -> bool {
        *self != Changes::default()
    }
}

#[derive(Default)]
pub struct State {
    pub link: Link,
    pub model: Option<&'static ModelInfo>,
    pub connection: Option<ConnectionMode>,
    pub devnode: Option<PathBuf>,
    pub simulated: bool,
    /// Last configuration read from the device.
    pub device: Option<DeviceConfig>,
    /// Local working copy edited by the pages.
    pub working: Option<DeviceConfig>,
    pub status: DeviceStatus,
    pub busy: bool,
    pub last_error: Option<String>,
    pub permission_denied: bool,
    pub settings: GuiSettings,
    pub profiles: Vec<StoredProfile>,
    /// Rolling log shown in diagnostics.
    pub log: Vec<String>,
    /// The device copy that kept edits were made against, set by
    /// [`State::forget_device`] until the next read.
    pub base: Option<DeviceConfig>,
}

impl State {
    pub fn dirty(&self) -> bool {
        self.working.is_some() && self.working != self.device
    }

    /// Forgets the device configuration before a worker restart. With
    /// `keep_edits` the working copy survives only if it holds unsaved edits;
    /// a clean copy is dropped so it follows the next read (whose content can
    /// differ, e.g. macros are only read with experimental features on).
    pub fn forget_device(&mut self, keep_edits: bool) {
        if keep_edits && self.dirty() {
            // Forgotten twice in a row: there is no device copy any more and
            // the earlier base still holds.
            if let Some(d) = self.device.take() {
                self.base = Some(d);
            }
        } else {
            self.working = None;
            self.base = None;
        }
        self.device = None;
    }

    /// Takes a freshly read configuration: follows it, carrying over only
    /// what the user edited. Restoring the whole working copy would write
    /// stale values over changes made on the mouse, or one connection mode's
    /// settings over the other's.
    fn take_read(&mut self, cfg: &DeviceConfig) {
        let base = self.base.take().or_else(|| self.device.clone());
        self.working = Some(match (self.working.take(), base) {
            (Some(w), Some(base)) => rebase(&base, w, cfg),
            // Edits made without ever reading the mouse: keep them whole.
            (Some(w), None) => w,
            (None, _) => cfg.clone(),
        });
    }

    /// Active DPI stage of the mouse (index), if known.
    pub fn device_stage(&self) -> Option<usize> {
        self.device.as_ref().map(|d| d.dpi.current)
    }

    /// Whether the pages have something to edit: a mouse that has been read.
    /// Kept edits alone (not read again yet) do not count.
    pub fn has_config(&self) -> bool {
        self.model.is_some() && self.device.is_some() && self.working.is_some()
    }
}

/// Applies the edits `base -> work` to the fresh read, field by field like the
/// driver's merge on write.
fn rebase(base: &DeviceConfig, work: DeviceConfig, fresh: &DeviceConfig) -> DeviceConfig {
    let mut out = fresh.clone();
    if work.polling_rate != base.polling_rate {
        out.polling_rate = work.polling_rate;
    }
    let stage_picked = work.dpi.current != base.dpi.current;
    if work.dpi.stages != base.dpi.stages || work.dpi.xy_independent != base.dpi.xy_independent {
        out.dpi = work.dpi;
        if !stage_picked && fresh.dpi.current < out.dpi.stages.len() {
            out.dpi.current = fresh.dpi.current;
        }
    } else if stage_picked && work.dpi.current < out.dpi.stages.len() {
        out.dpi.current = work.dpi.current;
    }
    if work.lighting.effect != base.lighting.effect {
        out.lighting.effect = work.lighting.effect;
    }
    for (effect, params) in work.lighting.params {
        if base.lighting.params.get(&effect) != Some(&params) {
            out.lighting.params.insert(effect, params);
        }
    }
    for (i, (action, slot)) in work.buttons.into_iter().zip(&mut out.buttons).enumerate() {
        if base.buttons.get(i) != Some(&action) {
            *slot = action;
        }
    }
    if work.macros != base.macros {
        out.macros = work.macros;
    }
    out
}

/// Adopts a device-side stage change into `cfg` if its `current` still
/// shows the previous device stage (i.e. the user did not pick a stage).
fn follow_stage(cfg: &mut DeviceConfig, old: usize, new: usize) -> bool {
    if cfg.dpi.current == old && new < cfg.dpi.stages.len() && cfg.dpi.current != new {
        cfg.dpi.current = new;
        true
    } else {
        false
    }
}

pub struct Controller {
    pub s: State,
    commands: Option<async_channel::Sender<Command>>,
    generation: u64,
    /// Simulator mode of the current worker.
    simulate: bool,
    /// Configuration sent with the last `Apply`, committed on the `Applied`
    /// that answers it. Cleared on errors and disconnects.
    pending_apply: Option<DeviceConfig>,
    /// A factory reset was sent; its `Applied` commits nothing.
    reset_pending: bool,
    /// The next read is a genuine connect (startup, replug, starting the
    /// simulator): load the default profile on top of it.
    load_default: bool,
    /// `TUXMOUSE_GUI_FAKE`: no worker at all, events are synthesised.
    fake: bool,
    changes: Changes,
    toasts: Vec<String>,
    /// Wall-clock "HH:MM:SS" for log lines.
    clock: fn() -> String,
    /// Save settings changes to disk (off for headless screenshot runs).
    persist: bool,
    /// Writes the settings file (replaced by tests).
    save: fn(&GuiSettings) -> Result<(), String>,
}

/// What the Qt side has to do after [`Controller::restart`].
#[derive(Debug, Clone)]
pub enum Start {
    /// Spawn a worker with these options.
    Worker { simulate: bool, experimental: bool },
    /// Fake mode: deliver these events after a short delay.
    Fake(Vec<Event>),
    /// Fake mode, nothing to do (no device).
    Nothing,
}

impl Controller {
    pub fn new(fake: bool, settings: GuiSettings, profiles: Vec<StoredProfile>) -> Self {
        Controller {
            s: State {
                settings,
                profiles,
                ..Default::default()
            },
            commands: None,
            generation: 0,
            simulate: false,
            pending_apply: None,
            reset_pending: false,
            load_default: true,
            fake,
            changes: Changes::default(),
            toasts: Vec::new(),
            clock: || String::new(),
            persist: true,
            save: settings::save_settings,
        }
    }

    pub fn set_persist(&mut self, persist: bool) {
        self.persist = persist;
    }

    pub fn set_clock(&mut self, clock: fn() -> String) {
        self.clock = clock;
    }

    pub fn take_changes(&mut self) -> Changes {
        std::mem::take(&mut self.changes)
    }

    pub fn take_toasts(&mut self) -> Vec<String> {
        std::mem::take(&mut self.toasts)
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toasts.push(msg.into());
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Whether the current/last worker runs the simulator. Never flips back
    /// to hardware on its own (Retry keeps the mode the user chose).
    pub fn simulate_mode(&self) -> bool {
        self.simulate
    }

    pub fn log(&mut self, line: impl Into<String>) {
        let line = line.into();
        log::info!("{line}");
        let t = (self.clock)();
        self.s.log.push(if t.is_empty() {
            line
        } else {
            format!("{t} {line}")
        });
        let n = self.s.log.len();
        if n > 200 {
            self.s.log.drain(..n - 200);
        }
        self.changes.status = true;
    }

    /// Edits the working copy; `f` returns `false` to signal "no change".
    pub fn edit(&mut self, f: impl FnOnce(&mut DeviceConfig) -> bool) -> bool {
        let changed = self.s.working.as_mut().is_some_and(f);
        self.keep_fixed_buttons();
        self.changes.working |= changed;
        changed
    }

    /// Replaces the working copy wholesale (profile load, revert).
    pub fn set_working(&mut self, cfg: DeviceConfig) {
        self.s.working = Some(cfg);
        self.keep_fixed_buttons();
        self.changes.working = true;
    }

    /// Slots that are not buttons follow the device in the working copy, so
    /// they never count as an edit.
    fn keep_fixed_buttons(&mut self) {
        let s = &mut self.s;
        if let (Some(m), Some(d), Some(w)) = (s.model, &s.device, &mut s.working) {
            m.keep_fixed_buttons(&mut w.buttons, &d.buttons);
        }
    }

    pub fn revert(&mut self) {
        if let Some(d) = self.s.device.clone() {
            self.set_working(d);
        }
    }

    pub fn update_settings(&mut self, f: impl FnOnce(&mut GuiSettings)) {
        f(&mut self.s.settings);
        if self.persist {
            if let Err(e) = (self.save)(&self.s.settings) {
                self.log(format!("could not save settings: {e}"));
                self.toast(format!("Could not save settings: {e}"));
            }
        }
        self.changes.settings = true;
    }

    pub fn reload_profiles(&mut self) {
        self.s.profiles = settings::load_profiles();
        self.changes.profiles = true;
    }

    // ------------------------------------------------------------------
    // Worker bridge
    // ------------------------------------------------------------------

    /// Sends a command; a closed channel just means "no worker".
    pub fn send(&mut self, cmd: Command) -> bool {
        let Some(tx) = self.commands.clone() else {
            return false;
        };
        match tx.try_send(cmd) {
            Ok(()) => true,
            Err(e) => {
                self.log(format!("worker unavailable: {e}"));
                false
            }
        }
    }

    /// Prepares a (re)start of the worker: bumps the generation (events of
    /// an older worker must be dropped by the caller), shuts the old worker
    /// down and resets the connection state. With `keep_edits` the unsaved
    /// working copy survives (Retry, the simulator, experimental features).
    pub fn restart(&mut self, simulate: bool, keep_edits: bool) -> Start {
        // Starting the simulator connects a new mouse.
        self.load_default |= simulate && !self.simulate;
        self.simulate = simulate;
        self.clear_pending();
        self.generation += 1;
        if let Some(old) = self.commands.take() {
            let _ = old.try_send(Command::Shutdown);
        }
        self.s.link = Link::NoDevice;
        self.s.model = None;
        self.s.forget_device(keep_edits);
        self.s.last_error = None;
        self.s.permission_denied = false;
        self.s.busy = false;
        self.changes.device = true;
        self.changes.working = true;
        self.changes.busy = true;

        if self.fake {
            let variant = std::env::var("TUXMOUSE_GUI_FAKE").unwrap_or_default();
            if self.generation == 1 && variant == "nodevice" {
                self.log("fake mode: no device");
                return Start::Nothing;
            }
            if self.generation == 1 && variant == "permission" {
                self.handle_event(Event::Error(
                    "permission denied opening /dev/hidraw3: install the TuxMouse udev rule".into(),
                ));
                return Start::Nothing;
            }
            self.log("fake mode: synthesising a simulated M811");
            let model = fake::m811_model();
            let mut cfg = fake::default_config(model);
            if std::env::var("TUXMOUSE_GUI_DEMO").is_ok_and(|v| v == "1") {
                fake::add_demo_content(&mut cfg);
            }
            return Start::Fake(vec![
                Event::Connected {
                    model,
                    connection: ConnectionMode::Wireless,
                    devnode: PathBuf::from("/dev/hidraw-fake"),
                    simulated: true,
                },
                Event::Config(Box::new(cfg)),
                Event::Status(fake::fake_status()),
                Event::ActiveStage { current: 0 },
            ]);
        }
        let experimental = self.s.settings.experimental_features;
        self.log(format!(
            "starting worker (simulate={simulate}, experimental={experimental})"
        ));
        Start::Worker {
            simulate,
            experimental,
        }
    }

    /// Attaches the command channel of a freshly spawned worker.
    pub fn attach(&mut self, commands: async_channel::Sender<Command>) {
        self.commands = Some(commands);
    }

    /// The worker's event channel closed.
    pub fn worker_stopped(&mut self) {
        self.log("worker stopped");
        self.commands = None;
        self.handle_event(Event::Disconnected);
    }

    /// Drops any outstanding Apply / factory reset.
    fn clear_pending(&mut self) {
        self.pending_apply = None;
        self.reset_pending = false;
    }

    pub fn handle_event(&mut self, ev: Event) {
        match ev {
            Event::Connected {
                model,
                connection,
                devnode,
                simulated,
            } => {
                self.log(format!(
                    "connected: {} via {:?} at {} (simulated={simulated})",
                    model.name,
                    connection,
                    devnode.display()
                ));
                let s = &mut self.s;
                s.link = Link::Connected;
                s.model = Some(model);
                s.connection = Some(connection);
                s.devnode = Some(devnode);
                s.simulated = simulated;
                s.permission_denied = false;
                s.last_error = None;
                self.changes.device = true;
            }
            Event::Disconnected => {
                self.log("disconnected");
                self.clear_pending();
                let s = &mut self.s;
                s.link = Link::NoDevice;
                s.model = None;
                // Unsaved edits stay in memory until the mouse is back.
                s.forget_device(true);
                self.load_default = true;
                s.busy = false;
                s.status = DeviceStatus::default();
                self.changes.device = true;
                self.changes.working = true;
                self.changes.busy = true;
                self.changes.status = true;
                self.changes.stage = true;
            }
            Event::Offline => {
                // Repeated by every poll while the mouse sleeps: log the change only.
                if self.s.link != Link::Offline {
                    self.log("mouse offline (receiver present)");
                }
                self.clear_pending();
                self.s.link = Link::Offline;
                self.changes.device = true;
            }
            Event::Config(cfg) => {
                self.log("configuration read");
                let reset = self.reset_pending;
                // A re-read (Retry, experimental toggle, reset) must not
                // create edits the user did not make.
                let load_default = std::mem::take(&mut self.load_default) && !reset;
                let s = &mut self.s;
                // Keep the user's unsaved edits; otherwise follow the device.
                // After a factory reset the device holds defaults: follow it.
                if reset {
                    s.working = None;
                }
                let clean = s.working.is_none() || s.working == s.device;
                s.take_read(&cfg);
                // Default profile: loaded into the working copy on connect.
                if load_default && clean {
                    if let Some(name) = s.settings.default_profile.clone() {
                        let model_id = s.model.map(|m| m.id);
                        let prof = s
                            .profiles
                            .iter()
                            .find(|p| p.name == name && Some(p.model_id.as_str()) == model_id)
                            .filter(|p| p.config.buttons.len() == cfg.buttons.len())
                            .map(|p| p.config.clone());
                        if prof.is_some() {
                            s.working = prof;
                        }
                    }
                }
                s.device = Some(*cfg);
                self.keep_fixed_buttons();
                let s = &mut self.s;
                if s.link == Link::NoDevice && s.model.is_some() {
                    s.link = Link::Connected;
                }
                self.changes.device = true;
                self.changes.working = true;
                self.changes.stage = true;
            }
            Event::Status(st) => {
                let s = &mut self.s;
                if s.model.is_some() {
                    s.link = if st.online {
                        Link::Connected
                    } else {
                        Link::Offline
                    };
                }
                s.status = st;
                self.changes.status = true;
                self.changes.device = true;
            }
            Event::Busy(b) => {
                self.s.busy = b;
                self.changes.busy = true;
            }
            Event::ActiveStage { current } => self.active_stage(current),
            Event::Applied => {
                if std::mem::take(&mut self.reset_pending) {
                    // The worker already sent the re-read defaults as Config.
                    self.log("factory defaults restored");
                    self.pending_apply = None;
                    self.toast("Factory defaults restored");
                    return;
                }
                self.log("settings applied");
                // The worker does not necessarily re-read; what was sent is
                // now on the device.
                if let Some(sent) = self.pending_apply.take() {
                    self.s.device = Some(sent);
                    self.changes.working = true;
                    self.changes.stage = true;
                } else if !self.fake {
                    // An unrelated error dropped the pending copy: re-read
                    // so the device copy catches up.
                    self.send(Command::Refresh);
                }
                self.toast("Settings saved to the mouse");
            }
            Event::Error(msg) => {
                self.log(format!("error: {msg}"));
                // Whatever was being written did not (fully) reach the mouse.
                self.clear_pending();
                let perm = msg.contains("udev") || msg.to_lowercase().contains("permission");
                let s = &mut self.s;
                s.permission_denied |= perm;
                s.last_error = Some(msg.clone());
                s.busy = false;
                self.changes.busy = true;
                self.changes.device = true;
                // The no-device page already explains permission problems.
                let shown_inline = perm && self.s.model.is_none();
                if !shown_inline {
                    self.toast(msg);
                }
            }
        }
    }

    /// A device-side DPI stage change (DPI button pressed on the mouse). The
    /// device copy always follows; the working copy (and an Apply in flight)
    /// follow too unless the user picked another stage there, so the change
    /// neither marks the copy dirty nor gets reverted by the next Apply.
    fn active_stage(&mut self, current: usize) {
        let Some(dev) = self.s.device.as_mut() else {
            return;
        };
        if current >= dev.dpi.stages.len() {
            return;
        }
        let old = dev.dpi.current;
        if old == current {
            return;
        }
        dev.dpi.current = current;
        if let Some(w) = self.s.working.as_mut() {
            follow_stage(w, old, current);
        }
        if let Some(p) = self.pending_apply.as_mut() {
            follow_stage(p, old, current);
        }
        self.log(format!("active DPI stage: {}", current + 1));
        self.changes.stage = true;
        self.changes.working = true;
    }

    /// Validates and sends the working copy to the device. Returns the
    /// configuration to deliver back in fake mode (no worker).
    pub fn apply(&mut self) -> Option<DeviceConfig> {
        let mut cfg = self.s.working.clone()?;
        let Some(model) = self.s.model else {
            self.toast("Connect the mouse first; your edits are kept");
            return None;
        };
        let Some(device) = self.s.device.clone() else {
            self.toast("The mouse has not been read yet; your edits are kept");
            return None;
        };
        let macros_known = self.s.settings.experimental_features || self.fake;
        // The driver never clears macro slots past the end of the list it is
        // given, so keep the device's trailing macros instead of pretending to
        // delete them.
        if macros_known && cfg.macros.len() < device.macros.len() {
            let kept = device.macros.len() - cfg.macros.len();
            cfg.macros
                .extend_from_slice(&device.macros[cfg.macros.len()..]);
            self.set_working(cfg.clone());
            self.toast(format!(
                "Removing macros from the mouse is not supported; \
                 {kept} trailing macro slot(s) were left unchanged"
            ));
            if cfg == device {
                return None;
            }
        }
        if let Err(e) = describe::validate(&cfg, model, macros_known, Some(&device)) {
            self.toast(e);
            return None;
        }
        if let Err(e) = macro_edit::check_macros(&cfg.macros, &device.macros, macros_known) {
            self.toast(e);
            return None;
        }
        if self.fake {
            return Some(cfg);
        }
        self.reset_pending = false;
        self.pending_apply = Some(cfg.clone());
        if !self.send(Command::Apply(Box::new(cfg))) {
            self.pending_apply = None;
            self.toast("The device worker is not running");
        }
        None
    }

    /// Fake mode: what the worker would answer to an Apply of `cfg`.
    pub fn fake_applied(&mut self, cfg: DeviceConfig) {
        self.handle_event(Event::Config(Box::new(cfg)));
        self.handle_event(Event::Busy(false));
        self.handle_event(Event::Applied);
    }

    pub fn factory_reset(&mut self) {
        if self.fake {
            if let Some(m) = self.s.model {
                let cfg = fake::default_config(m);
                self.s.working = None;
                self.handle_event(Event::Config(Box::new(cfg)));
                self.toast("Factory defaults restored");
            }
            return;
        }
        self.clear_pending();
        self.reset_pending = true;
        if !self.send(Command::FactoryReset) {
            self.reset_pending = false;
            self.toast("The device worker is not running");
        }
    }

    pub fn poll_status(&mut self) {
        if self.fake || self.s.model.is_none() {
            return;
        }
        self.send(Command::PollStatus);
    }

    /// Cheap active-stage check (only while connected and online).
    pub fn poll_stage(&mut self) {
        if self.fake || self.s.model.is_none() || self.s.link != Link::Connected {
            return;
        }
        self.send(Command::PollStage);
    }

    pub fn refresh(&mut self) {
        if self.fake {
            if let Some(dev) = self.s.device.clone() {
                self.handle_event(Event::Config(Box::new(dev)));
            }
            return;
        }
        self.send(Command::Refresh);
    }

    pub fn shutdown(&mut self) {
        if let Some(tx) = self.commands.take() {
            let _ = tx.try_send(Command::Shutdown);
        }
    }

    /// Turns experimental features on/off. The worker reads the flag at
    /// start, so it must be restarted (keeping unsaved edits): returns the
    /// start request when a restart is needed.
    pub fn set_experimental(&mut self, on: bool) -> Option<Start> {
        self.update_settings(|s| s.experimental_features = on);
        self.toast(if on {
            "Experimental features enabled"
        } else {
            "Experimental features disabled"
        });
        // Also without a mouse: the worker would keep the old value.
        if !self.fake {
            let sim = self.simulate;
            return Some(self.restart(sim, true));
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tuxmouse_core::model::{Macro, MacroEvent};

    /// A controller without a worker, settings file or profiles (no disk I/O).
    fn ctl() -> Controller {
        let mut c = Controller::new(false, GuiSettings::default(), Vec::new());
        c.set_persist(false);
        c
    }

    fn connected(c: &mut Controller) -> DeviceConfig {
        let model = fake::m811_model();
        c.handle_event(Event::Connected {
            model,
            connection: ConnectionMode::Wireless,
            devnode: PathBuf::from("/dev/null"),
            simulated: true,
        });
        let cfg = fake::default_config(model);
        c.handle_event(Event::Config(Box::new(cfg.clone())));
        cfg
    }

    fn edited(cfg: &DeviceConfig) -> DeviceConfig {
        let mut e = cfg.clone();
        e.macros.push(Macro {
            name: "m".into(),
            events: vec![MacroEvent::Delay(50)],
        });
        e
    }

    fn with_channel(c: &mut Controller) -> async_channel::Receiver<Command> {
        let (tx, rx) = async_channel::unbounded();
        c.attach(tx);
        rx
    }

    #[test]
    fn failed_apply_is_not_committed_by_a_later_factory_reset() {
        let mut c = ctl();
        let factory = connected(&mut c);
        let rejected = edited(&factory);
        c.set_working(rejected.clone());
        // Apply sent, then rejected by the worker.
        c.pending_apply = Some(rejected.clone());
        c.handle_event(Event::Error("Invalid setting".into()));
        assert!(c.pending_apply.is_none());
        assert!(c.s.dirty());

        // Factory reset: worker sends the re-read defaults, then Applied.
        c.reset_pending = true;
        c.handle_event(Event::Config(Box::new(factory.clone())));
        c.handle_event(Event::Applied);
        assert_eq!(c.s.device.as_ref(), Some(&factory));
        assert_eq!(c.s.working.as_ref(), Some(&factory));
        assert!(!c.s.dirty());
        assert!(!c.reset_pending);
    }

    #[test]
    fn applied_commits_only_the_pending_apply() {
        let mut c = ctl();
        let factory = connected(&mut c);
        let sent = edited(&factory);
        c.set_working(sent.clone());
        c.pending_apply = Some(sent.clone());
        c.handle_event(Event::Applied);
        assert_eq!(c.s.device.as_ref(), Some(&sent));
        assert!(!c.s.dirty());
        assert_eq!(c.take_toasts(), vec!["Settings saved to the mouse"]);
    }

    #[test]
    fn repeated_offline_polls_are_logged_once_per_sleep() {
        let mut c = ctl();
        connected(&mut c);
        let count = |c: &Controller| c.s.log.iter().filter(|l| l.contains("offline")).count();
        for _ in 0..3 {
            c.handle_event(Event::Offline);
            c.handle_event(Event::Status(DeviceStatus::default()));
        }
        assert_eq!(c.s.link, Link::Offline);
        assert_eq!(count(&c), 1);
        c.handle_event(Event::Status(fake::fake_status()));
        assert_eq!(c.s.link, Link::Connected);
        c.handle_event(Event::Offline);
        assert_eq!(count(&c), 2);
    }

    #[test]
    fn offline_and_disconnect_drop_the_pending_apply() {
        let mut c = ctl();
        let factory = connected(&mut c);
        c.pending_apply = Some(edited(&factory));
        c.handle_event(Event::Offline);
        assert!(c.pending_apply.is_none());
        c.reset_pending = true;
        c.handle_event(Event::Disconnected);
        assert!(!c.reset_pending);
    }

    #[test]
    fn restart_keeps_working_copy_only_when_dirty() {
        let cfg = fake::default_config(fake::m811_model());
        let mut s = State {
            device: Some(cfg.clone()),
            working: Some(cfg.clone()),
            ..Default::default()
        };
        s.forget_device(true);
        assert!(s.working.is_none(), "clean copy follows the next read");

        let mut s = State {
            device: Some(cfg.clone()),
            working: Some(edited(&cfg)),
            ..Default::default()
        };
        s.forget_device(true);
        assert_eq!(s.working, Some(edited(&cfg)));
        assert!(s.device.is_none());

        s.device = Some(cfg.clone());
        s.forget_device(false);
        assert!(s.working.is_none());
    }

    #[test]
    fn kept_edits_pick_up_macros_read_after_a_restart() {
        // Edits made with experimental off (no macros read), then turned on.
        let cfg = fake::default_config(fake::m811_model());
        let mut work = cfg.clone();
        work.dpi.xy_independent = !work.dpi.xy_independent;
        let mut s = State {
            device: Some(cfg.clone()),
            working: Some(work.clone()),
            ..Default::default()
        };
        s.forget_device(true);
        let read = edited(&cfg);
        s.take_read(&read);
        let w = s.working.as_ref().unwrap();
        assert_eq!(w.macros, read.macros);
        assert_eq!(w.dpi, work.dpi, "the user's edit is kept");
        assert!(s.base.is_none());
    }

    #[test]
    fn apply_refuses_macro_edits_without_experimental() {
        let mut c = ctl();
        let factory = connected(&mut c);
        let rx = with_channel(&mut c);
        let mut cfg = edited(&factory);
        cfg.macros[0].events.insert(0, MacroEvent::KeyDown(4));
        c.set_working(cfg);
        c.apply();
        assert!(rx.try_recv().is_err());
        assert!(c.pending_apply.is_none());

        c.s.settings.experimental_features = true;
        c.apply();
        assert!(matches!(rx.try_recv(), Ok(Command::Apply(_))));
        assert!(c.pending_apply.is_some());
    }

    #[test]
    fn apply_refuses_a_macro_starting_with_a_pause() {
        let mut c = ctl();
        let factory = connected(&mut c);
        let rx = with_channel(&mut c);
        c.s.settings.experimental_features = true;
        c.set_working(edited(&factory)); // macro = [Delay(50)]
        c.apply();
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn factory_reset_drops_the_pending_apply() {
        let mut c = ctl();
        let factory = connected(&mut c);
        let rx = with_channel(&mut c);
        c.pending_apply = Some(edited(&factory));
        c.factory_reset();
        assert!(matches!(rx.try_recv(), Ok(Command::FactoryReset)));
        assert!(c.reset_pending);
        assert!(c.pending_apply.is_none());
    }

    // ---- live DPI stage (Event::ActiveStage) ----

    #[test]
    fn active_stage_keeps_a_clean_copy_clean() {
        let mut c = ctl();
        connected(&mut c);
        c.take_changes();
        c.handle_event(Event::ActiveStage { current: 2 });
        assert_eq!(c.s.device_stage(), Some(2));
        assert_eq!(c.s.working.as_ref().unwrap().dpi.current, 2);
        assert!(!c.s.dirty());
        assert!(c.take_changes().stage);
        // Repeats and out-of-range stages change nothing.
        c.handle_event(Event::ActiveStage { current: 2 });
        c.handle_event(Event::ActiveStage { current: 42 });
        assert!(!c.take_changes().stage);
        assert_eq!(c.s.device_stage(), Some(2));
    }

    #[test]
    fn active_stage_follows_a_copy_dirty_elsewhere() {
        let mut c = ctl();
        connected(&mut c);
        c.edit(|w| crate::edits::set_polling_rate(w, &fake::M811, 1000));
        c.edit(|w| crate::edits::set_stage_dpi(w, &fake::M811, 3, 0, 900));
        c.handle_event(Event::ActiveStage { current: 1 });
        let w = c.s.working.as_ref().unwrap();
        assert_eq!(w.dpi.current, 1, "follows the mouse");
        assert_eq!(w.dpi.stages[3].x, 900, "edits are kept");
        assert!(c.s.dirty());
        // Reverting the other edits leaves nothing dirty.
        c.revert();
        assert!(!c.s.dirty());
    }

    #[test]
    fn explicit_stage_choice_is_kept() {
        let mut c = ctl();
        connected(&mut c);
        c.edit(|w| crate::edits::set_current_stage(w, 3));
        c.handle_event(Event::ActiveStage { current: 1 });
        assert_eq!(c.s.device_stage(), Some(1));
        assert_eq!(c.s.working.as_ref().unwrap().dpi.current, 3);
        assert!(c.s.dirty());
        // Picking the stage the mouse now shows makes the copy clean again.
        c.edit(|w| crate::edits::set_current_stage(w, 1));
        assert!(!c.s.dirty());
    }

    #[test]
    fn stage_change_during_apply_is_not_reverted() {
        let mut c = ctl();
        connected(&mut c);
        let rx = with_channel(&mut c);
        c.edit(|w| crate::edits::set_polling_rate(w, &fake::M811, 500));
        c.apply();
        assert!(matches!(rx.try_recv(), Ok(Command::Apply(_))));
        // DPI button pressed while the Apply is in flight.
        c.handle_event(Event::ActiveStage { current: 4 });
        c.handle_event(Event::Applied);
        assert_eq!(c.s.device_stage(), Some(4));
        assert_eq!(c.s.working.as_ref().unwrap().dpi.current, 4);
        assert!(!c.s.dirty());
    }

    #[test]
    fn stale_commit_is_fixed_by_the_next_stage_report() {
        // An Apply committed with a stale stage (e.g. a stage change the
        // poll had not seen yet); the worker re-announces the stage after it.
        let mut c = ctl();
        let factory = connected(&mut c);
        let mut sent = factory.clone();
        sent.polling_rate = tuxmouse_core::model::PollingRate::Hz1000;
        c.set_working(sent.clone());
        c.pending_apply = Some(sent);
        c.handle_event(Event::Applied);
        assert!(!c.s.dirty());
        c.handle_event(Event::ActiveStage { current: 3 });
        assert_eq!(c.s.device_stage(), Some(3));
        assert_eq!(c.s.working.as_ref().unwrap().dpi.current, 3);
        assert!(!c.s.dirty());
    }

    #[test]
    fn stage_poll_only_while_online() {
        let mut c = ctl();
        let rx = with_channel(&mut c);
        c.poll_stage();
        assert!(rx.try_recv().is_err(), "no device");
        connected(&mut c);
        c.poll_stage();
        assert!(matches!(rx.try_recv(), Ok(Command::PollStage)));
        c.handle_event(Event::Offline);
        c.poll_stage();
        assert!(rx.try_recv().is_err(), "offline");
        // Without a device copy the stage report is ignored.
        let mut d = ctl();
        d.handle_event(Event::ActiveStage { current: 1 });
        assert!(d.s.device.is_none());
    }

    /// End to end against the HAL's simulated M811: a DPI button press on the
    /// device reaches the working copy without making it dirty.
    #[test]
    fn simulator_stage_change_reaches_the_working_copy() {
        use std::time::{Duration, Instant};
        use tuxmouse_hal::sim::SimulatedM811;
        use tuxmouse_hal::worker::{WorkerOptions, spawn_with_sim};

        let sim = SimulatedM811::dongle();
        let handle = sim.handle();
        let mut c = ctl();
        let Start::Worker {
            simulate,
            experimental,
        } = c.restart(true, false)
        else {
            panic!("expected a worker start");
        };
        let w = spawn_with_sim(
            WorkerOptions {
                simulate,
                experimental,
            },
            sim,
        )
        .expect("spawn simulator worker");
        c.attach(w.commands.clone());
        let pump = |c: &mut Controller, until: &dyn Fn(&Controller) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(10);
            while !until(c) {
                assert!(Instant::now() < deadline, "timed out");
                if let Ok(ev) = w.events.try_recv() {
                    c.handle_event(ev);
                } else {
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        };
        pump(&mut c, &|c| c.s.has_config() && !c.s.busy);
        let start = c.s.device_stage().unwrap();
        let target = (start + 1) % c.s.device.as_ref().unwrap().dpi.stages.len();
        handle.set_active_stage(target);
        c.poll_stage();
        pump(&mut c, &|c| c.s.device_stage() == Some(target));
        assert_eq!(c.s.working.as_ref().unwrap().dpi.current, target);
        assert!(!c.s.dirty());
        c.shutdown();
    }

    // ---- unsaved edits, default profile, macro removal, save errors ----

    /// Some edit that does not touch the macros.
    fn edit_rate(c: &mut Controller) {
        assert!(c.edit(|w| crate::edits::set_polling_rate(w, &fake::M811, 500)));
    }

    /// `cfg` with changes made on the mouse: stage, effect and a side button.
    fn changed_on_the_mouse(cfg: &DeviceConfig) -> DeviceConfig {
        let mut m = cfg.clone();
        m.dpi.current = (m.dpi.current + 1) % m.dpi.stages.len();
        m.lighting.effect = *m
            .lighting
            .params
            .keys()
            .find(|e| **e != cfg.lighting.effect)
            .unwrap();
        m.buttons[5] = tuxmouse_core::model::ButtonAction::Disabled;
        assert_ne!(m.buttons[5], cfg.buttons[5]);
        m
    }

    fn replug(c: &mut Controller, read: &DeviceConfig) {
        c.handle_event(Event::Connected {
            model: fake::m811_model(),
            connection: ConnectionMode::Wired,
            devnode: PathBuf::from("/dev/null"),
            simulated: true,
        });
        c.handle_event(Event::Config(Box::new(read.clone())));
    }

    /// Only the polling-rate edit of `edit_rate` differs from `read`.
    fn assert_only_the_rate_differs(c: &Controller, read: &DeviceConfig) {
        let mut expected = read.clone();
        expected.polling_rate = tuxmouse_core::model::PollingRate::Hz500;
        assert_ne!(&expected, read);
        assert_eq!(c.s.device.as_ref(), Some(read));
        assert_eq!(c.s.working.as_ref(), Some(&expected));
        assert!(c.s.base.is_none());
    }

    #[test]
    fn experimental_toggle_restarts_the_worker_without_a_mouse() {
        let mut c = ctl();
        let rx = with_channel(&mut c);
        assert!(matches!(
            c.set_experimental(true),
            Some(Start::Worker {
                experimental: true,
                ..
            })
        ));
        assert!(matches!(rx.try_recv(), Ok(Command::Shutdown)));
    }

    #[test]
    fn replug_carries_over_only_the_edits() {
        for disconnects in [1, 2] {
            let mut c = ctl();
            let factory = connected(&mut c);
            edit_rate(&mut c);
            for _ in 0..disconnects {
                c.handle_event(Event::Disconnected);
                assert_eq!(c.s.base.as_ref(), Some(&factory));
                assert!(c.s.dirty());
            }
            let read = changed_on_the_mouse(&factory);
            replug(&mut c, &read);
            assert_only_the_rate_differs(&c, &read);
        }
    }

    #[test]
    fn a_dirty_re_read_follows_changes_made_on_the_mouse() {
        let mut c = ctl();
        let factory = connected(&mut c);
        edit_rate(&mut c);
        // Sleep / wake, or "Re-read From Mouse".
        c.handle_event(Event::Offline);
        let read = changed_on_the_mouse(&factory);
        c.handle_event(Event::Config(Box::new(read.clone())));
        assert_only_the_rate_differs(&c, &read);
    }

    #[test]
    fn a_read_that_matches_the_edits_is_clean() {
        let mut c = ctl();
        connected(&mut c);
        edit_rate(&mut c);
        let work = c.s.working.clone().unwrap();
        c.handle_event(Event::Disconnected);
        replug(&mut c, &work);
        assert!(!c.s.dirty());
    }

    #[test]
    fn edited_macros_are_kept_and_untouched_ones_follow() {
        let mut c = ctl();
        let dev = with_macros(&mut c);
        let mut read = dev.clone();
        read.macros[1].name = "changed".into();

        edit_rate(&mut c);
        c.handle_event(Event::Config(Box::new(read.clone())));
        assert_eq!(c.s.working.as_ref().unwrap().macros, read.macros);

        c.edit(|w| {
            w.macros[0].name = "mine".into();
            true
        });
        let work = c.s.working.as_ref().unwrap().macros.clone();
        c.handle_event(Event::Disconnected);
        replug(&mut c, &dev);
        assert_eq!(c.s.working.as_ref().unwrap().macros, work);
    }

    #[test]
    fn rebase_treats_dpi_like_the_driver() {
        let base = fake::default_config(fake::m811_model());
        let mut fresh = base.clone();
        fresh.dpi.current = 2;
        // Edited stages keep the stage the mouse shows...
        let mut work = base.clone();
        work.dpi.stages[0].x += 100;
        let out = rebase(&base, work.clone(), &fresh);
        assert_eq!(out.dpi.stages, work.dpi.stages);
        assert_eq!(out.dpi.current, 2);
        // ...unless the user picked one too.
        work.dpi.current = 3;
        assert_eq!(rebase(&base, work, &fresh).dpi.current, 3);
    }

    #[test]
    fn unplugging_drops_a_clean_copy() {
        let mut c = ctl();
        connected(&mut c);
        c.handle_event(Event::Disconnected);
        assert!(c.s.working.is_none());
        assert!(!c.s.dirty());
    }

    #[test]
    fn apply_without_a_readable_mouse_says_so() {
        let mut c = ctl();
        connected(&mut c);
        let rx = with_channel(&mut c);
        edit_rate(&mut c);
        c.handle_event(Event::Disconnected);
        assert!(c.apply().is_none());
        assert!(c.take_toasts()[0].contains("Connect the mouse"));

        // Connected again but not read yet.
        c.handle_event(Event::Connected {
            model: fake::m811_model(),
            connection: ConnectionMode::Wired,
            devnode: PathBuf::from("/dev/null"),
            simulated: true,
        });
        assert!(!c.s.has_config(), "no pages before the read");
        assert!(c.apply().is_none());
        assert!(c.take_toasts()[0].contains("not been read"));
        assert!(rx.try_recv().is_err());
        assert!(c.s.dirty());
    }

    /// A controller with a default profile (500 Hz, unlike the device).
    fn ctl_with_default() -> Controller {
        let model = fake::m811_model();
        let mut cfg = fake::default_config(model);
        cfg.polling_rate = tuxmouse_core::model::PollingRate::Hz500;
        let mut c = ctl();
        c.s.profiles = vec![StoredProfile::new("Default".to_string(), "", model.id, cfg)];
        c.s.settings.default_profile = Some("Default".into());
        c
    }

    #[test]
    fn default_profile_loads_on_genuine_connects() {
        let mut c = ctl_with_default();
        c.restart(false, true);
        connected(&mut c);
        assert!(c.s.dirty(), "startup");

        c.revert();
        c.handle_event(Event::Disconnected);
        connected(&mut c);
        assert!(c.s.dirty(), "replug");

        c.revert();
        c.restart(true, true);
        connected(&mut c);
        assert!(c.s.dirty(), "starting the simulator");
    }

    #[test]
    fn default_profile_is_not_loaded_by_a_re_read() {
        let mut c = ctl_with_default();
        c.restart(false, true);
        connected(&mut c);
        c.revert();
        // Retry.
        c.restart(false, true);
        connected(&mut c);
        assert!(!c.s.dirty());
        // Experimental toggle.
        assert!(c.set_experimental(true).is_some());
        connected(&mut c);
        assert!(!c.s.dirty());
    }

    #[test]
    fn default_profile_loads_on_a_retry_before_the_first_read() {
        let mut c = ctl_with_default();
        c.restart(false, true);
        c.restart(false, true);
        connected(&mut c);
        assert!(c.s.dirty());
    }

    /// Connected with experimental features on and two macros on the mouse.
    fn with_macros(c: &mut Controller) -> DeviceConfig {
        let mut dev = connected(c);
        for name in ["a", "b"] {
            dev.macros.push(Macro {
                name: name.into(),
                events: vec![MacroEvent::KeyDown(4), MacroEvent::KeyUp(4)],
            });
        }
        c.handle_event(Event::Config(Box::new(dev.clone())));
        c.s.settings.experimental_features = true;
        assert!(!c.s.dirty());
        dev
    }

    #[test]
    fn removing_macros_only_writes_nothing() {
        let mut c = ctl();
        let dev = with_macros(&mut c);
        let rx = with_channel(&mut c);
        c.edit(|w| {
            w.macros.pop();
            true
        });
        assert!(c.apply().is_none());
        assert!(rx.try_recv().is_err());
        assert!(c.pending_apply.is_none());
        assert_eq!(c.s.working.as_ref(), Some(&dev));
        assert!(!c.s.dirty());
        let toasts = c.take_toasts();
        assert!(toasts[0].contains("1 trailing macro slot(s)"), "{toasts:?}");
    }

    #[test]
    fn removed_macros_are_padded_in_the_write() {
        let mut c = ctl();
        let dev = with_macros(&mut c);
        let rx = with_channel(&mut c);
        c.edit(|w| {
            w.macros.clear();
            true
        });
        edit_rate(&mut c);
        c.apply();
        let Ok(Command::Apply(sent)) = rx.try_recv() else {
            panic!("expected an Apply");
        };
        assert_eq!(sent.macros, dev.macros);
        assert_eq!(c.s.working.as_ref(), Some(&*sent));
    }

    #[test]
    fn applied_after_an_unrelated_error_re_reads() {
        let mut c = ctl();
        connected(&mut c);
        let rx = with_channel(&mut c);
        edit_rate(&mut c);
        c.apply();
        let Ok(Command::Apply(sent)) = rx.try_recv() else {
            panic!("expected an Apply");
        };
        c.handle_event(Event::Error("poll failed".into()));
        c.handle_event(Event::Applied);
        assert!(matches!(rx.try_recv(), Ok(Command::Refresh)));
        c.handle_event(Event::Config(sent));
        assert!(!c.s.dirty());
    }

    #[test]
    fn a_failed_settings_save_is_reported() {
        let mut c = ctl();
        c.set_persist(true);
        c.save = |_| Err("disk full".into());
        c.update_settings(|s| s.close_to_tray = !s.close_to_tray);
        assert_eq!(c.take_toasts(), vec!["Could not save settings: disk full"]);
        assert!(c.take_changes().settings);
    }

    #[test]
    fn an_old_profile_never_changes_the_mode_switch() {
        use tuxmouse_core::model::ButtonAction;
        let mut c = ctl_with_default();
        let p = &mut c.s.profiles[0].config;
        p.buttons[7] = ButtonAction::Disabled;
        let old = p.clone();
        // Default profile on connect.
        let cfg = connected(&mut c);
        let fixed = cfg.buttons[7].clone();
        assert_ne!(fixed, ButtonAction::Disabled);
        assert_eq!(c.s.working.as_ref().unwrap().buttons[7], fixed);
        // Loading it by hand.
        c.revert();
        c.set_working(old);
        assert_eq!(c.s.working.as_ref().unwrap().buttons[7], fixed);
        // Edits of that slot do nothing.
        c.revert();
        c.edit(|w| {
            w.buttons[7] = ButtonAction::Disabled;
            true
        });
        assert!(!c.s.dirty());
    }
}
