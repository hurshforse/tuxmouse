//! TuxMouse: Qt 6 / Kirigami configurator for gaming mice.
//!
//! The business logic lives in Qt-free modules (`state`, `edits`, `action`,
//! `macro_edit`, `keycap`, `mouse_geom`, `led`, `view`, `theme`), exposed to
//! the QML UI (`qml/`) through one cxx-qt QObject (`bridge::Backend`).
//!
//! Command line: `tuxmouse [--minimized] [--simulate] [--debug]`.
//!
//! TuxMouse sits in the system tray (KStatusNotifierItem, `cpp/tray.cpp`)
//! with the battery level drawn into its icon; closing the window hides it
//! there. Only one instance runs per session (KDBusService::Unique): a
//! second launch raises the first one's window.
//! Development-only switches (not part of the UI):
//! * `TUXMOUSE_SIMULATE=1` – same as `--simulate` (built-in simulated M811).
//! * `TUXMOUSE_GUI_FAKE=1`  – no worker; inject a fake connected M811
//!   (`=nodevice` / `=permission` start on the no-device page instead).
//! * `TUXMOUSE_GUI_DEMO=1` – fake mode with sample macros and remaps.
//! * `TUXMOUSE_GUI_BUTTON=<slot>` – preselected button.
//! * `TUXMOUSE_GUI_PAGE=<name>` – initial page (buttons, performance,
//!   lighting, macros, profiles, device).
//! * `TUXMOUSE_GUI_SIZE=<w>x<h>` – initial window size.
//! * `--screenshot <dir>` (or `TUXMOUSE_GUI_SCREENSHOT=<dir>`) – grab every
//!   page in light and dark into `<dir>/qt_<page>_<theme>.png`, then quit.
//!   Run it headless: `QT_QPA_PLATFORM=offscreen TUXMOUSE_SIMULATE=1`.
//!   Screenshot runs never create the tray item or the D-Bus service.
//! * `--render-tray-icons <dir>` – write the tray icon states (see
//!   `tray::sample_views`) as `<dir>/tray_*.png` plus `tray_sheet.png`, then
//!   exit. Needs no display and no device.
//! * `TUXMOUSE_GUI_NO_TRAY=1` – no tray item and no single-instance service.
//! * `TUXMOUSE_GUI_UNIQUE=1` – single-instance service also in simulator /
//!   fake mode (normally only instances that may open hardware are unique).

mod action;
mod autostart;
mod bridge;
mod describe;
mod edits;
mod fake;
mod keycap;
mod keys;
mod led;
mod macro_edit;
mod mouse_geom;
mod settings;
mod state;
mod theme;
mod tray;
mod view;

#[derive(Debug, Default)]
struct Flags {
    simulate: bool,
    debug: bool,
    screenshot: Option<String>,
    minimized: bool,
    render_tray_icons: Option<String>,
}

fn parse_flags() -> Result<Flags, String> {
    let mut f = Flags::default();
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--simulate" => f.simulate = true,
            "--debug" => f.debug = true,
            "--minimized" => f.minimized = true,
            "--render-tray-icons" => {
                f.render_tray_icons =
                    Some(args.next().ok_or("--render-tray-icons needs a directory")?);
            }
            "--screenshot" => {
                f.screenshot = Some(args.next().ok_or("--screenshot needs a directory")?);
            }
            "-h" | "--help" => {
                println!(
                    "Usage: tuxmouse [--minimized] [--simulate] [--debug]\n\n  \
                     --minimized  start hidden in the system tray\n  \
                     --simulate   use the built-in simulated M811 instead of hardware\n  \
                     --debug      verbose logging"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown option: {other}")),
        }
    }
    if std::env::var("TUXMOUSE_SIMULATE").is_ok_and(|v| v == "1") {
        f.simulate = true;
    }
    if f.screenshot.is_none() {
        f.screenshot = std::env::var("TUXMOUSE_GUI_SCREENSHOT")
            .ok()
            .filter(|v| !v.is_empty());
    }
    Ok(f)
}

fn main() {
    let flags = match parse_flags() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("tuxmouse: {e}");
            std::process::exit(2);
        }
    };
    let level = if flags.debug {
        "debug"
    } else {
        "warn,tuxmouse=info"
    };
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or(level)).init();

    if let Some(dir) = flags.render_tray_icons {
        let specs: Vec<serde_json::Value> = tray::sample_views()
            .into_iter()
            .map(|(name, v)| {
                serde_json::json!({
                    "name": name,
                    "text": v.icon_text,
                    "level": v.level as i32,
                    "charging": v.charging,
                    "dim": v.dim as i32,
                })
            })
            .collect();
        let ok = bridge::qobject::tuxmouse_render_tray_icons(
            &dir,
            &serde_json::Value::Array(specs).to_string(),
        );
        std::process::exit(if ok { 0 } else { 1 });
    }

    let fake = std::env::var("TUXMOUSE_GUI_FAKE").is_ok_and(|v| !v.is_empty() && v != "0");
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let opts = bridge::Options {
        // Development paths never touch hardware.
        simulate: flags.simulate || fake || flags.screenshot.is_some(),
        fake,
        page: env("TUXMOUSE_GUI_PAGE"),
        button: env("TUXMOUSE_GUI_BUTTON").parse().unwrap_or(0),
        size: env("TUXMOUSE_GUI_SIZE"),
        screenshot_dir: flags.screenshot.clone().unwrap_or_default(),
        minimized: flags.minimized,
    };
    // Headless screenshot runs stay off the session bus entirely.
    let tray = flags.screenshot.is_none()
        && !std::env::var("TUXMOUSE_GUI_NO_TRAY").is_ok_and(|v| !v.is_empty() && v != "0");
    // Only instances that may open the real device must be unique; a
    // simulated one never touches hardware.
    // (`TUXMOUSE_GUI_UNIQUE=1` forces it for testing with the simulator.)
    let single_instance =
        tray && (!opts.simulate || std::env::var("TUXMOUSE_GUI_UNIQUE").is_ok_and(|v| v == "1"));
    let _ = bridge::OPTIONS.set(opts);

    cxx_qt::init_qml_module!("io.github.tuxmouse");
    let code = bridge::qobject::tuxmouse_run_app(tray, single_instance);
    // "Quit" sent Command::Shutdown; let the worker finish and close the
    // device before the process ends.
    bridge::wait_for_worker(std::time::Duration::from_secs(2));
    std::process::exit(code);
}
