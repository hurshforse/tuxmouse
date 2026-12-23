//! The QML-facing `Backend` QObject: a thin cxx-qt layer over
//! [`crate::state::Controller`]. All business logic lives in Qt-free modules;
//! this file converts arguments, forwards worker events onto the Qt thread
//! and turns accumulated [`crate::state::Changes`] into property updates
//! and signals.
//!
//! Threading: the device worker runs on its own thread and reports through
//! an `async_channel`. One forwarder thread per worker blocks on that
//! channel and hands every event to the Qt (GUI) thread with
//! `CxxQtThread::queue`; the closure checks the worker generation so events
//! of a replaced worker are dropped. The GUI thread never blocks: commands
//! are sent with `try_send` on an unbounded channel.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("tuxmouse-gui/cpp/app.h");
        fn tuxmouse_run_app(tray: bool, single_instance: bool) -> i32;
        #[allow(clippy::too_many_arguments)]
        fn tuxmouse_tray_update(
            text: &str,
            level: i32,
            charging: bool,
            dim: i32,
            info: &str,
            title: &str,
            subtitle: &str,
        );
        fn tuxmouse_render_tray_icons(dir: &str, specs_json: &str) -> bool;
        fn tuxmouse_apply_scheme(scheme_path: &str, entries: &[u32]);
        fn tuxmouse_set_clipboard(text: &str);
        fn tuxmouse_grab_window(path: &str) -> bool;
        fn tuxmouse_local_file(url: &str) -> String;
        fn tuxmouse_time_hms() -> String;
        fn tuxmouse_toolkit_version() -> String;
    }

    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    #[auto_cxx_name]
    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, link)]
        #[qproperty(bool, connected)]
        #[qproperty(bool, simulated)]
        #[qproperty(bool, fake)]
        #[qproperty(QString, model_name)]
        #[qproperty(QString, model_full_name)]
        #[qproperty(QString, connection)]
        #[qproperty(i32, battery_percent)]
        #[qproperty(bool, charging)]
        #[qproperty(bool, online)]
        #[qproperty(bool, busy)]
        #[qproperty(bool, dirty)]
        #[qproperty(bool, experimental)]
        #[qproperty(QString, theme)]
        #[qproperty(QString, status_message)]
        #[qproperty(bool, permission_denied)]
        #[qproperty(i32, active_stage)]
        #[qproperty(i32, active_dpi)]
        #[qproperty(QString, active_stage_color)]
        #[qproperty(QString, config_json)]
        #[qproperty(QString, model_json)]
        #[qproperty(QString, status_json)]
        #[qproperty(QString, profiles_json)]
        #[qproperty(QString, static_json)]
        #[qproperty(bool, capturing)]
        #[qproperty(QString, capture_chips)]
        #[qproperty(i32, recording_macro)]
        #[qproperty(QString, initial_page)]
        #[qproperty(i32, initial_button)]
        #[qproperty(QString, initial_size)]
        #[qproperty(QString, screenshot_dir)]
        #[qproperty(QString, udev_command)]
        #[qproperty(QString, udev_help)]
        #[qproperty(QString, version)]
        #[qproperty(bool, close_to_tray)]
        #[qproperty(bool, tray_notice_shown)]
        #[qproperty(bool, autostart)]
        #[qproperty(bool, autostart_minimized)]
        #[qproperty(bool, start_minimized)]
        type Backend = super::BackendRust;

        /// A short message for the user (passive notification).
        #[qsignal]
        fn toast(self: Pin<&mut Backend>, message: QString);

        /// Starts the worker (or fake mode). Called once by QML.
        #[qinvokable]
        fn start(self: Pin<&mut Backend>);
        #[qinvokable]
        fn retry(self: Pin<&mut Backend>);
        #[qinvokable]
        fn start_simulator(self: Pin<&mut Backend>);
        #[qinvokable]
        fn shutdown(self: Pin<&mut Backend>);

        #[qinvokable]
        fn apply(self: Pin<&mut Backend>);
        #[qinvokable]
        fn revert(self: Pin<&mut Backend>);
        #[qinvokable]
        fn refresh(self: Pin<&mut Backend>);
        #[qinvokable]
        fn factory_reset(self: Pin<&mut Backend>);
        #[qinvokable]
        fn poll_stage(self: Pin<&mut Backend>);
        #[qinvokable]
        fn poll_status(self: Pin<&mut Backend>);

        // ---- buttons ----
        #[qinvokable]
        fn set_button_category(self: Pin<&mut Backend>, slot: i32, cat: &QString);
        #[qinvokable]
        fn set_button_spec(self: Pin<&mut Backend>, slot: i32, spec: &QString);
        #[qinvokable]
        fn restore_button_default(self: Pin<&mut Backend>, slot: i32);
        /// mode 0 = shortcut (2 keys + modifiers), 1 = fire key (1 key).
        #[qinvokable]
        fn capture_start(self: Pin<&mut Backend>, slot: i32, mode: i32);
        #[qinvokable]
        fn capture_press(self: Pin<&mut Backend>, scancode: i32, autorepeat: bool);
        #[qinvokable]
        fn capture_release(self: Pin<&mut Backend>, scancode: i32, autorepeat: bool);
        #[qinvokable]
        fn capture_cancel(self: Pin<&mut Backend>);

        // ---- performance ----
        #[qinvokable]
        fn set_stage_dpi(self: Pin<&mut Backend>, stage: i32, axis: i32, dpi: i32);
        #[qinvokable]
        fn set_stage_color(self: Pin<&mut Backend>, stage: i32, color: &QString);
        #[qinvokable]
        fn set_current_stage(self: Pin<&mut Backend>, stage: i32);
        #[qinvokable]
        fn add_stage(self: Pin<&mut Backend>);
        #[qinvokable]
        fn remove_stage(self: Pin<&mut Backend>, stage: i32);
        #[qinvokable]
        fn set_xy_independent(self: Pin<&mut Backend>, on: bool);
        #[qinvokable]
        fn set_polling_rate(self: Pin<&mut Backend>, hz: i32);

        // ---- lighting ----
        #[qinvokable]
        fn set_effect(self: Pin<&mut Backend>, id: &QString);
        #[qinvokable]
        fn set_effect_param(self: Pin<&mut Backend>, name: &QString, value: i32);
        #[qinvokable]
        fn set_effect_color(self: Pin<&mut Backend>, index: i32, color: &QString);
        #[qinvokable]
        fn add_effect_color(self: Pin<&mut Backend>);
        #[qinvokable]
        fn remove_effect_color(self: Pin<&mut Backend>, index: i32);
        /// LED colours of the preview at time `t` (JSON).
        #[qinvokable]
        fn led_frame(self: &Backend, t: f64) -> QString;

        // ---- macros ----
        #[qinvokable]
        fn add_macro(self: Pin<&mut Backend>) -> i32;
        #[qinvokable]
        fn rename_macro(self: Pin<&mut Backend>, index: i32, name: &QString);
        #[qinvokable]
        fn delete_macro(self: Pin<&mut Backend>, index: i32);
        /// op: 0 = up, 1 = down, 2 = remove.
        #[qinvokable]
        fn macro_event_op(self: Pin<&mut Backend>, index: i32, event: i32, op: i32);
        #[qinvokable]
        fn set_macro_delay(self: Pin<&mut Backend>, index: i32, event: i32, ms: i32);
        #[qinvokable]
        fn insert_macro_delay(self: Pin<&mut Backend>, index: i32, ms: i32);
        #[qinvokable]
        fn insert_macro_click(self: Pin<&mut Backend>, index: i32, button: i32);
        #[qinvokable]
        fn record_start(self: Pin<&mut Backend>, index: i32);
        #[qinvokable]
        fn record_stop(self: Pin<&mut Backend>);
        /// Returns whether the key was consumed. `fixed_ms` <= 0 records real pauses.
        #[qinvokable]
        fn record_key(
            self: Pin<&mut Backend>,
            scancode: i32,
            down: bool,
            autorepeat: bool,
            fixed_ms: i32,
        ) -> bool;

        // ---- profiles ----
        #[qinvokable]
        fn suggest_profile_name(self: &Backend) -> QString;
        #[qinvokable]
        fn save_profile(self: Pin<&mut Backend>, name: &QString);
        #[qinvokable]
        fn load_profile(self: Pin<&mut Backend>, name: &QString);
        #[qinvokable]
        fn rename_profile(self: Pin<&mut Backend>, old: &QString, new_name: &QString);
        #[qinvokable]
        fn duplicate_profile(self: Pin<&mut Backend>, name: &QString);
        #[qinvokable]
        fn delete_profile(self: Pin<&mut Backend>, name: &QString);
        #[qinvokable]
        fn import_profile(self: Pin<&mut Backend>, url: &QString);
        #[qinvokable]
        fn export_profile(self: Pin<&mut Backend>, name: &QString, url: &QString);
        #[qinvokable]
        fn set_default_profile(self: Pin<&mut Backend>, name: &QString);
        #[qinvokable]
        fn add_app_rule(self: Pin<&mut Backend>, pattern: &QString);
        #[qinvokable]
        fn set_app_rule_profile(self: Pin<&mut Backend>, index: i32, name: &QString);
        #[qinvokable]
        fn remove_app_rule(self: Pin<&mut Backend>, index: i32);

        // ---- app ----
        /// "system", "light" or "dark".
        #[qinvokable]
        fn choose_theme(self: Pin<&mut Backend>, theme: &QString);
        #[qinvokable]
        fn enable_experimental(self: Pin<&mut Backend>, on: bool);
        #[qinvokable]
        fn copy_diagnostics(self: Pin<&mut Backend>);

        // ---- tray / autostart ----
        /// "Keep running in the system tray" when the window is closed.
        #[qinvokable]
        fn change_close_to_tray(self: Pin<&mut Backend>, on: bool);
        /// Records that the one-time "still running in the tray" notice was shown.
        #[qinvokable]
        fn mark_tray_notice_shown(self: Pin<&mut Backend>);
        /// Writes or removes the XDG autostart entry.
        #[qinvokable]
        fn change_autostart(self: Pin<&mut Backend>, on: bool);
        /// Whether the autostart entry starts hidden in the tray.
        #[qinvokable]
        fn change_autostart_minimized(self: Pin<&mut Backend>, on: bool);
        /// Re-reads the autostart entry (the user may have removed it).
        #[qinvokable]
        fn refresh_autostart(self: Pin<&mut Backend>);
        #[qinvokable]
        fn copy_text(self: Pin<&mut Backend>, text: &QString, message: &QString);
        /// Development aid: saves a PNG of the window.
        #[qinvokable]
        fn save_screenshot(self: &Backend, path: &QString) -> bool;
        /// Simulator only: presses the DPI button on the simulated mouse so
        /// it switches to `stage` (picked up by the next stage poll).
        #[qinvokable]
        fn sim_press_dpi_stage(self: &Backend, stage: i32) -> bool;
    }

    impl cxx_qt::Threading for Backend {}
}

use crate::action::{self, ActionSpec, Cat};
use crate::keycap::{Capture, Step};
use crate::macro_edit::Recorder;
use crate::state::{Changes, Controller, Link, Start};
use crate::{autostart, edits, led, settings, theme, tray, view};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use qobject::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tuxmouse_core::model::ButtonAction;
use tuxmouse_core::store::Theme;
use tuxmouse_hal::worker::{self, Event, WorkerOptions};

/// Command-line / environment options, set by `main` before Qt starts.
#[derive(Debug, Clone, Default)]
pub struct Options {
    pub simulate: bool,
    pub fake: bool,
    pub page: String,
    pub button: usize,
    pub size: String,
    pub screenshot_dir: String,
    /// `--minimized`: start hidden in the tray (if a tray host exists).
    pub minimized: bool,
}

pub static OPTIONS: std::sync::OnceLock<Options> = std::sync::OnceLock::new();

/// A receiver on the current worker's event channel. The channel closes when
/// the worker thread has returned (and released the device), which is what
/// [`wait_for_worker`] waits for at exit.
static WORKER_EVENTS: std::sync::Mutex<Option<async_channel::Receiver<Event>>> =
    std::sync::Mutex::new(None);

/// After the Qt event loop has ended (the UI already sent
/// `Command::Shutdown`): waits up to `timeout` for the worker to finish its
/// current transaction and exit, so quitting never cuts a HID write short.
/// Returns whether it stopped in time.
pub fn wait_for_worker(timeout: Duration) -> bool {
    let rx = WORKER_EVENTS.lock().ok().and_then(|mut g| g.take());
    let Some(rx) = rx else {
        return true;
    };
    let deadline = Instant::now() + timeout;
    while !rx.is_closed() {
        if Instant::now() >= deadline {
            log::warn!("worker did not stop within {timeout:?}");
            return false;
        }
        // Drain so the channel does not grow while we wait.
        while rx.try_recv().is_ok() {}
        std::thread::sleep(Duration::from_millis(20));
    }
    log::info!("worker stopped");
    true
}

pub struct BackendRust {
    ctl: Controller,
    capture: Capture,
    capture_slot: Option<usize>,
    capture_mode: i32,
    recorder: Recorder,
    started: bool,
    /// Handle of the simulated mouse (simulator mode only).
    sim: Option<tuxmouse_hal::sim::SimHandle>,
    /// Last state pushed to the tray icon.
    tray_view: Option<tray::TrayView>,

    link: QString,
    connected: bool,
    simulated: bool,
    fake: bool,
    model_name: QString,
    model_full_name: QString,
    connection: QString,
    battery_percent: i32,
    charging: bool,
    online: bool,
    busy: bool,
    dirty: bool,
    experimental: bool,
    theme: QString,
    status_message: QString,
    permission_denied: bool,
    active_stage: i32,
    active_dpi: i32,
    active_stage_color: QString,
    config_json: QString,
    model_json: QString,
    status_json: QString,
    profiles_json: QString,
    static_json: QString,
    capturing: bool,
    capture_chips: QString,
    recording_macro: i32,
    initial_page: QString,
    initial_button: i32,
    initial_size: QString,
    screenshot_dir: QString,
    udev_command: QString,
    udev_help: QString,
    version: QString,
    close_to_tray: bool,
    tray_notice_shown: bool,
    autostart: bool,
    autostart_minimized: bool,
    start_minimized: bool,
}

fn theme_id(t: Theme) -> &'static str {
    match t {
        Theme::System => "system",
        Theme::Light => "light",
        Theme::Dark => "dark",
    }
}

fn apply_theme(t: Theme) {
    let file = theme::scheme_file(t);
    let entries: Vec<u32> = theme::scheme_text(t, file.as_deref())
        .map(|text| {
            theme::palette(&text)
                .into_iter()
                .flat_map(|(g, r, c)| [u32::from(g), u32::from(r), c])
                .collect()
        })
        .unwrap_or_default();
    let path = file
        .filter(|_| !entries.is_empty())
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    tuxmouse_apply_scheme(&path, &entries);
}

fn clock() -> String {
    tuxmouse_time_hms()
}

impl Default for BackendRust {
    fn default() -> Self {
        let opts = OPTIONS.get().cloned().unwrap_or_default();
        let (settings, profiles) = (settings::load_settings(), settings::load_profiles());
        let mut ctl = Controller::new(opts.fake, settings, profiles);
        ctl.set_clock(clock);
        // Headless screenshot runs switch themes; never save that.
        ctl.set_persist(opts.screenshot_dir.is_empty());
        let theme = ctl.s.settings.theme;
        let experimental = ctl.s.settings.experimental_features;
        let (close_to_tray, tray_notice_shown) = (
            ctl.s.settings.close_to_tray,
            ctl.s.settings.tray_notice_shown,
        );
        let auto = autostart::dir()
            .map(|d| autostart::status_in(&d))
            .unwrap_or_default();
        BackendRust {
            ctl,
            capture: Capture::default(),
            capture_slot: None,
            capture_mode: 0,
            recorder: Recorder::default(),
            started: false,
            sim: None,
            tray_view: None,
            link: QString::from("nodevice"),
            connected: false,
            simulated: false,
            fake: opts.fake,
            model_name: QString::default(),
            model_full_name: QString::default(),
            connection: QString::default(),
            battery_percent: -1,
            charging: false,
            online: false,
            busy: false,
            dirty: false,
            experimental,
            theme: QString::from(theme_id(theme)),
            status_message: QString::default(),
            permission_denied: false,
            active_stage: -1,
            active_dpi: 0,
            active_stage_color: QString::from("#000000"),
            config_json: QString::from("null"),
            model_json: QString::from("null"),
            status_json: QString::from("{}"),
            profiles_json: QString::from("{\"profiles\":[],\"rules\":[],\"defaultProfile\":\"\"}"),
            static_json: QString::from(&view::static_json().to_string()),
            capturing: false,
            capture_chips: QString::from("[]"),
            recording_macro: -1,
            initial_page: QString::from(&opts.page),
            initial_button: i32::try_from(opts.button).unwrap_or(0),
            initial_size: QString::from(&opts.size),
            screenshot_dir: QString::from(&opts.screenshot_dir),
            udev_command: QString::default(),
            udev_help: QString::default(),
            version: QString::from(tuxmouse_core::version::VERSION),
            close_to_tray,
            tray_notice_shown,
            autostart: auto.enabled,
            autostart_minimized: !auto.enabled || auto.minimized,
            start_minimized: opts.minimized,
        }
    }
}

fn idx(v: i32) -> Option<usize> {
    usize::try_from(v).ok()
}

impl qobject::Backend {
    fn ctl(self: Pin<&mut Self>) -> &mut Controller {
        &mut self.rust_mut().get_mut().ctl
    }

    /// Pushes everything that changed to the QML properties and emits the
    /// queued toasts.
    fn sync(mut self: Pin<&mut Self>) {
        let ch = self.as_mut().ctl().take_changes();
        let toasts = self.as_mut().ctl().take_toasts();
        self.as_mut().sync_changes(ch);
        for t in toasts {
            self.as_mut().toast(QString::from(&t));
        }
    }

    fn sync_changes(mut self: Pin<&mut Self>, ch: Changes) {
        if !ch.any() {
            return;
        }
        let s = &self.ctl.s;
        let link = match s.link {
            Link::NoDevice => "nodevice",
            Link::Offline => "offline",
            Link::Connected => "connected",
        };
        let connected = s.link == Link::Connected && s.has_config();
        let model = s.model;
        let simulated = s.simulated;
        let busy = s.busy;
        let dirty = s.dirty();
        let status = s.status.clone();
        let conn = match s.status.connection.or(s.connection) {
            Some(tuxmouse_core::model::ConnectionMode::Wired) => "wired",
            Some(tuxmouse_core::model::ConnectionMode::Wireless) => "wireless",
            None => "",
        };
        let last_error = s.last_error.clone().unwrap_or_default();
        let permission = s.permission_denied;
        let experimental = s.settings.experimental_features;
        let theme = theme_id(s.settings.theme);
        let stage = s.device_stage().and_then(|i| {
            let st = s.device.as_ref()?.dpi.stages.get(i)?;
            Some((i, st.x, view::hex(st.color)))
        });
        // Without a model (unplugged, unsaved edits kept) there is nothing to show.
        let config = (ch.working || ch.device).then(|| match (s.working.as_ref(), model) {
            (Some(w), Some(m)) => view::config_json(w, m).to_string(),
            _ => "null".to_string(),
        });
        let model_json = ch.device.then(|| {
            model
                .map(|m| view::model_json(m).to_string())
                .unwrap_or_else(|| "null".into())
        });
        let status_json = view::status_json(s).to_string();
        let profiles =
            (ch.profiles || ch.settings || ch.device).then(|| view::profiles_json(s).to_string());

        self.as_mut().set_link(QString::from(link));
        self.as_mut().set_simulated(simulated);
        self.as_mut().set_model_name(QString::from(
            model.map(|m| view::short_name(m.name)).unwrap_or(""),
        ));
        self.as_mut()
            .set_model_full_name(QString::from(model.map(|m| m.name).unwrap_or("")));
        self.as_mut().set_connection(QString::from(conn));
        self.as_mut()
            .set_battery_percent(status.battery_percent.map(i32::from).unwrap_or(-1));
        self.as_mut().set_charging(status.charging == Some(true));
        self.as_mut().set_online(status.online);
        self.as_mut().set_status_message(QString::from(&last_error));
        if permission {
            // Checked again each time: the rule may have been installed
            // meanwhile.
            let (help, cmd) = view::udev_help(tuxmouse_hal::worker::udev_rule_installed());
            self.as_mut().set_udev_help(QString::from(help));
            self.as_mut().set_udev_command(QString::from(cmd));
        }
        self.as_mut().set_permission_denied(permission);
        self.as_mut().set_experimental(experimental);
        self.as_mut().set_theme(QString::from(theme));
        if let Some(m) = model_json {
            self.as_mut().set_model_json(QString::from(&m));
        }
        if let Some(c) = config {
            self.as_mut().set_config_json(QString::from(&c));
        }
        self.as_mut().set_status_json(QString::from(&status_json));
        if let Some(p) = profiles {
            self.as_mut().set_profiles_json(QString::from(&p));
        }
        match stage {
            Some((i, dpi, color)) => {
                self.as_mut()
                    .set_active_stage(i32::try_from(i).unwrap_or(-1));
                self.as_mut()
                    .set_active_dpi(i32::try_from(dpi).unwrap_or(0));
                self.as_mut().set_active_stage_color(QString::from(&color));
            }
            None => {
                self.as_mut().set_active_stage(-1);
                self.as_mut().set_active_dpi(0);
            }
        }
        self.as_mut().set_dirty(dirty);
        let (close_to_tray, notice) = (
            self.ctl.s.settings.close_to_tray,
            self.ctl.s.settings.tray_notice_shown,
        );
        self.as_mut().set_close_to_tray(close_to_tray);
        self.as_mut().set_tray_notice_shown(notice);
        self.as_mut().sync_tray();
        // Last: QML switches pages on this, everything else is in place.
        self.as_mut().set_connected(connected);
        // After `dirty` and `connected`: the quit prompt reads them when this changes.
        self.as_mut().set_busy(busy);
    }

    /// Pushes the tray icon state to C++ when anything visible changed.
    fn sync_tray(mut self: Pin<&mut Self>) {
        let v = tray::view(&tray::TrayInput::from_state(&self.ctl.s));
        if self.tray_view.as_ref() == Some(&v) {
            return;
        }
        tuxmouse_tray_update(
            &v.icon_text,
            v.level as i32,
            v.charging,
            v.dim as i32,
            &v.info,
            &v.tooltip_title,
            &v.tooltip_subtitle,
        );
        self.as_mut().rust_mut().get_mut().tray_view = Some(v);
    }

    fn edit(
        mut self: Pin<&mut Self>,
        f: impl FnOnce(&mut tuxmouse_core::model::DeviceConfig) -> bool,
    ) {
        self.as_mut().ctl().edit(f);
        self.sync();
    }

    fn model(&self) -> Option<&'static tuxmouse_core::caps::ModelInfo> {
        self.ctl.s.model
    }

    /// Runs a restart request from the controller.
    fn launch(mut self: Pin<&mut Self>, start: Start) {
        let generation = self.ctl.generation();
        match start {
            Start::Nothing => {}
            Start::Fake(events) => {
                let qt = self.qt_thread();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(150));
                    let _ = qt.queue(move |mut b| {
                        if b.ctl.generation() != generation {
                            return;
                        }
                        for ev in events {
                            b.as_mut().ctl().handle_event(ev);
                        }
                        b.sync();
                    });
                });
            }
            Start::Worker {
                simulate,
                experimental,
            } => {
                let opts = WorkerOptions {
                    simulate,
                    experimental,
                };
                let spawned = if simulate {
                    // Same as `worker::spawn` in simulator mode, but keeps the
                    // simulated mouse's handle (see `sim_press_dpi_stage`).
                    let sim = tuxmouse_hal::sim::SimulatedM811::dongle();
                    self.as_mut().rust_mut().get_mut().sim = Some(sim.handle());
                    worker::spawn_with_sim(opts, sim)
                } else {
                    self.as_mut().rust_mut().get_mut().sim = None;
                    worker::spawn(opts)
                };
                let handle = match spawned {
                    Ok(h) => h,
                    Err(e) => {
                        self.as_mut()
                            .ctl()
                            .handle_event(Event::Error(worker::friendly_error(&e)));
                        self.sync();
                        return;
                    }
                };
                self.as_mut().ctl().attach(handle.commands);
                let events = handle.events;
                if let Ok(mut g) = WORKER_EVENTS.lock() {
                    *g = Some(events.clone());
                }
                let qt = self.qt_thread();
                let reader = std::thread::Builder::new()
                    .name("tuxmouse-events".into())
                    .spawn(move || {
                        while let Ok(ev) = events.recv_blocking() {
                            let ok = qt
                                .queue(move |mut b| {
                                    if b.ctl.generation() == generation {
                                        b.as_mut().ctl().handle_event(ev);
                                        b.sync();
                                    }
                                })
                                .is_ok();
                            if !ok {
                                return; // the Backend is gone
                            }
                        }
                        // Channel closed: the worker is gone.
                        let _ = qt.queue(move |mut b| {
                            if b.ctl.generation() == generation {
                                b.as_mut().ctl().worker_stopped();
                                b.sync();
                            }
                        });
                    });
                if let Err(e) = reader {
                    // Nothing would read the worker's events: stop it.
                    if let Ok(mut g) = WORKER_EVENTS.lock() {
                        *g = None;
                    }
                    let ctl = self.as_mut().ctl();
                    ctl.shutdown();
                    ctl.handle_event(Event::Error(format!(
                        "could not start the device event thread: {e}"
                    )));
                }
            }
        }
        self.sync();
    }

    fn restart(mut self: Pin<&mut Self>, simulate: bool) {
        self.as_mut().stop_input();
        let start = self.as_mut().ctl().restart(simulate, true);
        self.launch(start);
    }

    fn stop_input(mut self: Pin<&mut Self>) {
        self.as_mut().capture_cancel();
        self.as_mut().record_stop();
    }

    pub fn start(mut self: Pin<&mut Self>) {
        if self.started {
            return;
        }
        self.as_mut().rust_mut().get_mut().started = true;
        apply_theme(self.ctl.s.settings.theme);
        let simulate = OPTIONS.get().is_some_and(|o| o.simulate || o.fake);
        self.restart(simulate);
    }

    pub fn retry(mut self: Pin<&mut Self>) {
        let sim = self.ctl.simulate_mode();
        self.as_mut().restart(sim);
    }

    pub fn start_simulator(self: Pin<&mut Self>) {
        self.restart(true);
    }

    pub fn shutdown(mut self: Pin<&mut Self>) {
        self.as_mut().ctl().shutdown();
    }

    pub fn apply(mut self: Pin<&mut Self>) {
        if let Some(cfg) = self.as_mut().ctl().apply() {
            // Fake mode: answer like the worker would, after a moment.
            self.as_mut().ctl().handle_event(Event::Busy(true));
            let generation = self.ctl.generation();
            let qt = self.qt_thread();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(600));
                let _ = qt.queue(move |mut b| {
                    if b.ctl.generation() == generation {
                        b.as_mut().ctl().fake_applied(cfg);
                        b.sync();
                    }
                });
            });
        }
        self.sync();
    }

    pub fn revert(mut self: Pin<&mut Self>) {
        self.as_mut().ctl().revert();
        self.sync();
    }

    pub fn refresh(mut self: Pin<&mut Self>) {
        self.as_mut().ctl().refresh();
        self.sync();
    }

    pub fn factory_reset(mut self: Pin<&mut Self>) {
        self.as_mut().ctl().factory_reset();
        self.sync();
    }

    pub fn poll_stage(mut self: Pin<&mut Self>) {
        self.as_mut().ctl().poll_stage();
    }

    pub fn poll_status(mut self: Pin<&mut Self>) {
        self.as_mut().ctl().poll_status();
    }

    // ---- buttons ----

    fn set_action(mut self: Pin<&mut Self>, slot: usize, action: ButtonAction) {
        let model = self.model();
        let assignable = |i: usize| {
            model
                .and_then(|m| m.buttons.get(i))
                .is_none_or(|b| b.assignable)
        };
        let refused = self
            .ctl
            .s
            .working
            .as_ref()
            .is_some_and(|c| action::removes_last_left(c, slot, &action, assignable));
        if refused {
            self.as_mut()
                .ctl()
                .toast("At least one button must keep the left click");
            self.sync();
            return;
        }
        self.edit(|c| match c.buttons.get_mut(slot) {
            Some(b) if *b != action => {
                *b = action;
                true
            }
            _ => false,
        });
    }

    pub fn set_button_category(self: Pin<&mut Self>, slot: i32, cat: &QString) {
        let (Some(slot), Some(cat)) = (idx(slot), Cat::from_id(&String::from(cat))) else {
            return;
        };
        // Re-picking the current type must not reset its settings.
        let current = self
            .ctl
            .s
            .working
            .as_ref()
            .and_then(|c| c.buttons.get(slot));
        if current.is_some_and(|a| action::cat_of(a) == cat) {
            return;
        }
        if let Some(a) = action::default_for(cat) {
            self.set_action(slot, a);
        }
    }

    pub fn set_button_spec(self: Pin<&mut Self>, slot: i32, spec: &QString) {
        let Some(slot) = idx(slot) else { return };
        let spec: ActionSpec = match serde_json::from_str(&String::from(spec)) {
            Ok(s) => s,
            Err(e) => {
                log::warn!("bad action spec: {e}");
                return;
            }
        };
        let model = self.model();
        if let Some(a) = spec.to_action(model) {
            self.set_action(slot, a);
        }
    }

    pub fn restore_button_default(self: Pin<&mut Self>, slot: i32) {
        let Some(slot) = idx(slot) else { return };
        if let Some(b) = self.model().and_then(|m| m.buttons.get(slot)) {
            let a = (b.default_action)();
            self.set_action(slot, a);
        }
    }

    fn show_capture(mut self: Pin<&mut Self>) {
        let (m, k) = self.capture.current();
        let chips = crate::keys::combo_parts(m, k);
        let active = self.capture.active();
        self.as_mut().set_capture_chips(QString::from(
            &serde_json::to_string(&chips).unwrap_or_default(),
        ));
        self.as_mut().set_capturing(active);
    }

    pub fn capture_start(mut self: Pin<&mut Self>, slot: i32, mode: i32) {
        let Some(slot) = idx(slot) else { return };
        {
            let r = self.as_mut().rust_mut().get_mut();
            r.capture_slot = Some(slot);
            r.capture_mode = mode;
            if mode == 1 {
                r.capture.start(1, false);
            } else {
                r.capture.start(2, true);
            }
        }
        self.show_capture();
    }

    fn capture_step(mut self: Pin<&mut Self>, step: Step) {
        match step {
            Step::Ignored | Step::Progress => {}
            Step::Cancelled => {
                self.as_mut().rust_mut().get_mut().capture_slot = None;
            }
            Step::Done(m, k) => {
                let (slot, mode) = {
                    let r = self.as_mut().rust_mut().get_mut();
                    (r.capture_slot.take(), r.capture_mode)
                };
                if let Some(slot) = slot {
                    let current = self
                        .ctl
                        .s
                        .working
                        .as_ref()
                        .and_then(|c| c.buttons.get(slot).cloned());
                    let action = if mode == 1 {
                        match current {
                            Some(ButtonAction::FireKey {
                                count, interval_ms, ..
                            }) => ButtonAction::FireKey {
                                key: k[0],
                                count,
                                interval_ms,
                            },
                            _ => ButtonAction::FireKey {
                                key: k[0],
                                count: 3,
                                interval_ms: 50,
                            },
                        }
                    } else {
                        tuxmouse_core::keys::key_binding(m, k)
                    };
                    self.as_mut().set_action(slot, action);
                }
            }
        }
        self.show_capture();
    }

    pub fn capture_press(mut self: Pin<&mut Self>, scancode: i32, autorepeat: bool) {
        let code = u32::try_from(scancode).unwrap_or(0);
        let step = self
            .as_mut()
            .rust_mut()
            .get_mut()
            .capture
            .press_scancode(code, autorepeat);
        self.capture_step(step);
    }

    pub fn capture_release(mut self: Pin<&mut Self>, scancode: i32, autorepeat: bool) {
        let code = u32::try_from(scancode).unwrap_or(0);
        let step = self
            .as_mut()
            .rust_mut()
            .get_mut()
            .capture
            .release_scancode(code, autorepeat);
        self.capture_step(step);
    }

    pub fn capture_cancel(mut self: Pin<&mut Self>) {
        {
            let r = self.as_mut().rust_mut().get_mut();
            r.capture.cancel();
            r.capture_slot = None;
        }
        self.show_capture();
    }

    // ---- performance ----

    pub fn set_stage_dpi(self: Pin<&mut Self>, stage: i32, axis: i32, dpi: i32) {
        let (Some(i), Some(m), Ok(v)) = (idx(stage), self.model(), u32::try_from(dpi)) else {
            return;
        };
        self.edit(|c| edits::set_stage_dpi(c, m, i, u8::from(axis == 1), v));
    }

    pub fn set_stage_color(self: Pin<&mut Self>, stage: i32, color: &QString) {
        let (Some(i), Some(rgb)) = (idx(stage), view::parse_hex(&String::from(color))) else {
            return;
        };
        self.edit(|c| edits::set_stage_color(c, i, rgb));
    }

    pub fn set_current_stage(self: Pin<&mut Self>, stage: i32) {
        let Some(i) = idx(stage) else { return };
        self.edit(|c| edits::set_current_stage(c, i));
    }

    pub fn add_stage(self: Pin<&mut Self>) {
        let Some(m) = self.model() else { return };
        self.edit(|c| edits::add_stage(c, m));
    }

    pub fn remove_stage(self: Pin<&mut Self>, stage: i32) {
        let Some(i) = idx(stage) else { return };
        self.edit(|c| edits::remove_stage(c, i));
    }

    pub fn set_xy_independent(self: Pin<&mut Self>, on: bool) {
        self.edit(|c| edits::set_xy_independent(c, on));
    }

    pub fn set_polling_rate(self: Pin<&mut Self>, hz: i32) {
        let (Some(m), Ok(hz)) = (self.model(), u32::try_from(hz)) else {
            return;
        };
        self.edit(|c| edits::set_polling_rate(c, m, hz));
    }

    // ---- lighting ----

    pub fn set_effect(self: Pin<&mut Self>, id: &QString) {
        let (Some(m), Some(e)) = (self.model(), edits::effect_from_id(&String::from(id))) else {
            return;
        };
        self.edit(|c| edits::set_effect(c, m, e));
    }

    pub fn set_effect_param(self: Pin<&mut Self>, name: &QString, value: i32) {
        let Some(m) = self.model() else { return };
        let name = String::from(name);
        self.edit(|c| edits::set_effect_param(c, m, &name, value));
    }

    pub fn set_effect_color(self: Pin<&mut Self>, index: i32, color: &QString) {
        let (Some(i), Some(rgb)) = (idx(index), view::parse_hex(&String::from(color))) else {
            return;
        };
        let Some(m) = self.model() else { return };
        self.edit(|c| edits::set_effect_color(c, m, i, rgb));
    }

    pub fn add_effect_color(self: Pin<&mut Self>) {
        let Some(m) = self.model() else { return };
        self.edit(|c| edits::add_effect_color(c, m));
    }

    pub fn remove_effect_color(self: Pin<&mut Self>, index: i32) {
        let (Some(i), Some(m)) = (idx(index), self.model()) else {
            return;
        };
        self.edit(|c| edits::remove_effect_color(c, m, i));
    }

    pub fn led_frame(&self, t: f64) -> QString {
        let (Some(m), Some(c)) = (self.ctl.s.model, self.ctl.s.working.as_ref()) else {
            return QString::from("{}");
        };
        let e = c.lighting.effect;
        let bri = m.effect_caps(e).is_some_and(|c| c.brightness);
        let p = c.lighting.params.get(&e);
        let j = led::frame_json(
            e,
            p,
            m.lighting.max_speed,
            m.lighting.max_brightness,
            bri,
            t,
        );
        QString::from(&j.to_string())
    }

    // ---- macros ----

    pub fn add_macro(mut self: Pin<&mut Self>) -> i32 {
        let Some(m) = self.model() else { return -1 };
        let mut created = None;
        self.as_mut().ctl().edit(|c| {
            created = edits::add_macro(c, m);
            created.is_some()
        });
        if created.is_none() {
            self.as_mut().ctl().toast(format!(
                "The mouse can store at most {} macros",
                m.max_macros
            ));
        }
        self.sync();
        created.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1)
    }

    pub fn rename_macro(self: Pin<&mut Self>, index: i32, name: &QString) {
        let Some(i) = idx(index) else { return };
        let name = String::from(name);
        self.edit(|c| edits::rename_macro(c, i, &name));
    }

    pub fn delete_macro(mut self: Pin<&mut Self>, index: i32) {
        let Some(i) = idx(index) else { return };
        self.as_mut().record_stop();
        self.edit(|c| edits::delete_macro(c, i));
    }

    pub fn macro_event_op(self: Pin<&mut Self>, index: i32, event: i32, op: i32) {
        let (Some(mi), Some(ei), Ok(op)) = (idx(index), idx(event), u8::try_from(op)) else {
            return;
        };
        self.edit(|c| edits::macro_event_op(c, mi, ei, op));
    }

    pub fn set_macro_delay(self: Pin<&mut Self>, index: i32, event: i32, ms: i32) {
        let (Some(mi), Some(ei), Ok(ms)) = (idx(index), idx(event), u32::try_from(ms)) else {
            return;
        };
        self.edit(|c| edits::set_macro_delay(c, mi, ei, ms));
    }

    /// Appends events; returns false (and toasts) when refused.
    fn push_events(
        mut self: Pin<&mut Self>,
        mi: usize,
        evs: Vec<tuxmouse_core::model::MacroEvent>,
    ) -> bool {
        let Some(m) = self.model() else { return false };
        let mut err = None;
        self.as_mut()
            .ctl()
            .edit(|c| match edits::append_macro_events(c, m, mi, evs) {
                Ok(changed) => changed,
                Err(e) => {
                    err = Some(e);
                    false
                }
            });
        let ok = err.is_none();
        if let Some(e) = err {
            self.as_mut().ctl().toast(e);
        }
        self.sync();
        ok
    }

    pub fn insert_macro_delay(self: Pin<&mut Self>, index: i32, ms: i32) {
        let Some(mi) = idx(index) else { return };
        let ms = u32::try_from(ms).unwrap_or(50).max(1);
        self.push_events(mi, vec![tuxmouse_core::model::MacroEvent::Delay(ms)]);
    }

    pub fn insert_macro_click(self: Pin<&mut Self>, index: i32, button: i32) {
        let Some(mi) = idx(index) else { return };
        let b = idx(button)
            .and_then(|i| crate::keys::MOUSE_BUTTONS.get(i).copied())
            .unwrap_or(tuxmouse_core::model::MouseButton::Left);
        self.push_events(mi, edits::click_events(b));
    }

    pub fn record_start(mut self: Pin<&mut Self>, index: i32) {
        self.as_mut().capture_cancel();
        self.as_mut().rust_mut().get_mut().recorder.start();
        self.set_recording_macro(index);
    }

    pub fn record_stop(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().get_mut().recorder.stop();
        self.set_recording_macro(-1);
    }

    pub fn record_key(
        mut self: Pin<&mut Self>,
        scancode: i32,
        down: bool,
        autorepeat: bool,
        fixed_ms: i32,
    ) -> bool {
        let Some(mi) = idx(self.recording_macro) else {
            return false;
        };
        if !self.recorder.active() {
            return false;
        }
        let Some(hid) = crate::keys::hid_from_scancode(u32::try_from(scancode).unwrap_or(0)) else {
            return true;
        };
        if hid == crate::keycap::ESC {
            // Esc stops recording (on release, so its release is not recorded).
            if !down {
                self.record_stop();
            }
            return true;
        }
        if autorepeat {
            return true;
        }
        let fixed = u32::try_from(fixed_ms).ok().filter(|v| *v > 0);
        let evs =
            self.as_mut()
                .rust_mut()
                .get_mut()
                .recorder
                .key_at(hid, down, fixed, Instant::now());
        if let Some(evs) = evs {
            if !self.as_mut().push_events(mi, evs) {
                self.record_stop();
            }
        }
        true
    }

    // ---- profiles ----

    fn profile_names(&self) -> Vec<String> {
        self.ctl.s.profiles.iter().map(|p| p.name.clone()).collect()
    }

    pub fn suggest_profile_name(&self) -> QString {
        QString::from(&settings::unique_name("My profile", &self.profile_names()))
    }

    pub fn save_profile(mut self: Pin<&mut Self>, name: &QString) {
        let name = String::from(name).trim().to_string();
        let (Some(cfg), Some(model)) = (self.ctl.s.working.clone(), self.model()) else {
            return;
        };
        if name.is_empty() {
            return;
        }
        let name = settings::unique_name(&name, &self.profile_names());
        let p = settings::StoredProfile::new(name.clone(), "", model.id, cfg);
        match settings::save_profile(&p) {
            Ok(()) => {
                self.as_mut().ctl().reload_profiles();
                self.as_mut().ctl().toast(format!("Saved “{name}”"));
            }
            Err(e) => self
                .as_mut()
                .ctl()
                .toast(format!("Could not save profile: {e}")),
        }
        self.sync();
    }

    pub fn load_profile(mut self: Pin<&mut Self>, name: &QString) {
        let name = String::from(name);
        let p = self.ctl.s.profiles.iter().find(|p| p.name == name).cloned();
        let (Some(p), Some(model)) = (p, self.model()) else {
            return;
        };
        let ctl = self.as_mut().ctl();
        if p.model_id != model.id {
            ctl.toast(format!(
                "“{}” was saved for a different mouse model",
                p.name
            ));
        } else if p.config.buttons.len() != model.buttons.len() {
            ctl.toast("This profile does not match the button layout of the mouse");
        } else {
            ctl.set_working(p.config);
            ctl.toast(format!(
                "Loaded “{name}” — press Apply to write it to the mouse"
            ));
        }
        self.sync();
    }

    pub fn rename_profile(mut self: Pin<&mut Self>, old: &QString, new_name: &QString) {
        let (old, new) = (String::from(old), String::from(new_name).trim().to_string());
        if new.is_empty() || new == old {
            return;
        }
        let taken: Vec<String> = self
            .profile_names()
            .into_iter()
            .filter(|n| *n != old)
            .collect();
        let new = settings::unique_name(&new, &taken);
        let ctl = self.as_mut().ctl();
        match settings::rename_profile(&old, &new) {
            Err(e) => ctl.toast(format!("Rename failed: {e}")),
            Ok(()) => {
                ctl.update_settings(|s| {
                    if s.default_profile.as_deref() == Some(old.as_str()) {
                        s.default_profile = Some(new.clone());
                    }
                    for r in &mut s.app_rules {
                        if r.profile_name == old {
                            r.profile_name = new.clone();
                        }
                    }
                });
                ctl.reload_profiles();
            }
        }
        self.sync();
    }

    pub fn duplicate_profile(mut self: Pin<&mut Self>, name: &QString) {
        let name = String::from(name);
        let names = self.profile_names();
        let p = self.ctl.s.profiles.iter().find(|p| p.name == name).cloned();
        if let Some(mut p) = p {
            p.name = settings::unique_name(&format!("{name} copy"), &names);
            let ctl = self.as_mut().ctl();
            match settings::save_profile(&p) {
                Ok(()) => ctl.reload_profiles(),
                Err(e) => ctl.toast(format!("Could not save profile: {e}")),
            }
        }
        self.sync();
    }

    pub fn delete_profile(mut self: Pin<&mut Self>, name: &QString) {
        let name = String::from(name);
        let ctl = self.as_mut().ctl();
        match settings::delete_profile(&name) {
            Err(e) => ctl.toast(format!("Could not delete: {e}")),
            Ok(()) => ctl.update_settings(|s| settings::forget_profile(s, &name)),
        }
        ctl.reload_profiles();
        self.sync();
    }

    pub fn import_profile(mut self: Pin<&mut Self>, url: &QString) {
        let path = tuxmouse_local_file(&String::from(url));
        if path.is_empty() {
            return;
        }
        let ctl = self.as_mut().ctl();
        match settings::import_profile(&PathBuf::from(&path)) {
            Ok(p) => {
                ctl.reload_profiles();
                ctl.toast(format!("Imported “{}”", p.name));
            }
            Err(e) => ctl.toast(format!("Import failed: {e}")),
        }
        self.sync();
    }

    pub fn export_profile(mut self: Pin<&mut Self>, name: &QString, url: &QString) {
        let path = tuxmouse_local_file(&String::from(url));
        if path.is_empty() {
            return;
        }
        let path = PathBuf::from(path);
        let ctl = self.as_mut().ctl();
        match settings::export_profile(&String::from(name), &path) {
            Ok(()) => ctl.toast(format!("Exported to {}", path.display())),
            Err(e) => ctl.toast(format!("Export failed: {e}")),
        }
        self.sync();
    }

    pub fn set_default_profile(mut self: Pin<&mut Self>, name: &QString) {
        let name = String::from(name);
        let v = (!name.is_empty()).then_some(name);
        self.as_mut()
            .ctl()
            .update_settings(|s| s.default_profile = v);
        self.sync();
    }

    pub fn add_app_rule(mut self: Pin<&mut Self>, pattern: &QString) {
        let id = String::from(pattern).trim().to_string();
        let first = self.ctl.s.profiles.first().map(|p| p.name.clone());
        let ctl = self.as_mut().ctl();
        match first {
            None => ctl.toast("Save a profile first"),
            Some(_) if id.is_empty() => {}
            Some(profile) => ctl.update_settings(|s| {
                s.app_rules.push(settings::AppRule {
                    app_id_pattern: id,
                    profile_name: profile,
                })
            }),
        }
        self.sync();
    }

    pub fn set_app_rule_profile(mut self: Pin<&mut Self>, index: i32, name: &QString) {
        let (Some(i), name) = (idx(index), String::from(name)) else {
            return;
        };
        self.as_mut().ctl().update_settings(|s| {
            if let Some(r) = s.app_rules.get_mut(i) {
                r.profile_name = name;
            }
        });
        self.sync();
    }

    pub fn remove_app_rule(mut self: Pin<&mut Self>, index: i32) {
        let Some(i) = idx(index) else { return };
        self.as_mut().ctl().update_settings(|s| {
            if i < s.app_rules.len() {
                s.app_rules.remove(i);
            }
        });
        self.sync();
    }

    // ---- app ----

    pub fn choose_theme(mut self: Pin<&mut Self>, theme: &QString) {
        let t = match String::from(theme).as_str() {
            "light" => Theme::Light,
            "dark" => Theme::Dark,
            _ => Theme::System,
        };
        apply_theme(t);
        self.as_mut().ctl().update_settings(|s| s.theme = t);
        self.sync();
    }

    pub fn enable_experimental(mut self: Pin<&mut Self>, on: bool) {
        if self.ctl.s.settings.experimental_features == on {
            return;
        }
        self.as_mut().stop_input();
        match self.as_mut().ctl().set_experimental(on) {
            Some(start) => self.launch(start),
            None => self.sync(),
        }
    }

    pub fn copy_diagnostics(mut self: Pin<&mut Self>) {
        let report = view::report(&self.ctl.s, &tuxmouse_toolkit_version());
        tuxmouse_set_clipboard(&report);
        self.as_mut()
            .ctl()
            .toast("Diagnostics copied to the clipboard");
        self.sync();
    }

    // ---- tray / autostart ----

    pub fn change_close_to_tray(mut self: Pin<&mut Self>, on: bool) {
        self.as_mut()
            .ctl()
            .update_settings(|s| s.close_to_tray = on);
        self.sync();
    }

    pub fn mark_tray_notice_shown(mut self: Pin<&mut Self>) {
        self.as_mut()
            .ctl()
            .update_settings(|s| s.tray_notice_shown = true);
        self.sync();
    }

    /// Writes the autostart entry for (`enabled`, `minimized`), then
    /// re-reads it so the properties show what is really on disk.
    ///
    /// Refused in simulator and fake mode: the entry would start the
    /// hardware build at the next login (and development runs must not
    /// touch the real autostart directory).
    fn write_autostart(mut self: Pin<&mut Self>, enabled: bool, minimized: bool) {
        let dev_mode = self.simulated
            || self.fake
            || self.ctl.simulate_mode()
            || OPTIONS.get().is_some_and(|o| o.simulate || o.fake);
        if dev_mode {
            log::info!("autostart: not changed in simulator mode");
            self.as_mut()
                .ctl()
                .toast("Start on login is not available in simulator mode");
            self.as_mut().sync();
            self.refresh_autostart();
            return;
        }
        let result = match autostart::dir() {
            Some(dir) => autostart::set_in(&dir, enabled, &autostart::current_program(), minimized)
                .map_err(|e| format!("{}: {e}", autostart::file_in(&dir).display())),
            None => Err("no home directory".to_string()),
        };
        if let Err(e) = result {
            log::warn!("autostart: {e}");
            self.as_mut()
                .ctl()
                .toast(format!("Could not change the login start: {e}"));
            self.as_mut().sync();
        }
        self.refresh_autostart();
    }

    pub fn change_autostart(self: Pin<&mut Self>, on: bool) {
        let minimized = self.autostart_minimized;
        self.write_autostart(on, minimized);
    }

    pub fn change_autostart_minimized(mut self: Pin<&mut Self>, on: bool) {
        if self.autostart {
            self.write_autostart(true, on);
        } else {
            // Remembered for when "Start on login" is switched on.
            self.as_mut().set_autostart_minimized(on);
        }
    }

    pub fn refresh_autostart(mut self: Pin<&mut Self>) {
        let st = autostart::dir()
            .map(|d| autostart::status_in(&d))
            .unwrap_or_default();
        self.as_mut().set_autostart(st.enabled);
        if st.enabled {
            self.as_mut().set_autostart_minimized(st.minimized);
        }
    }

    pub fn copy_text(mut self: Pin<&mut Self>, text: &QString, message: &QString) {
        tuxmouse_set_clipboard(&String::from(text));
        let msg = String::from(message);
        if !msg.is_empty() {
            self.as_mut().ctl().toast(msg);
            self.sync();
        }
    }

    pub fn save_screenshot(&self, path: &QString) -> bool {
        tuxmouse_grab_window(&String::from(path))
    }

    pub fn sim_press_dpi_stage(&self, stage: i32) -> bool {
        match (&self.sim, idx(stage)) {
            (Some(h), Some(i)) => {
                h.set_active_stage(i);
                true
            }
            _ => false,
        }
    }
}
