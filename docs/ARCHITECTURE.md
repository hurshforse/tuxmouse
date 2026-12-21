# TuxMouse Architecture

TuxMouse is a Cargo workspace with four crates. Hardware access is kept strictly separate from
presentation: the core and the hardware layer have no Qt, and the GUI talks to the hardware only
through the worker.

```
crates/
  tuxmouse-core   Pure data model, validation, profile (de)serialisation, key names. No I/O, no unsafe.
  tuxmouse-hal    Hardware abstraction: hidraw transport, mock transport, discovery, hotplug,
                  driver trait and the M811 driver, the device simulator, and the worker thread.
  tuxmouse-gui    The `tuxmouse` app. Qt 6, Kirigami and QML, built with cxx-qt 0.10. Qt-free logic
                  modules, one cxx-qt QObject bridge, and C++ helpers for the app and the tray.
  tuxmouse-cli    Diagnostics and scripting tool (`tuxmousectl`).
```

## GUI layout

```
crates/tuxmouse-gui/
  src/main.rs         Command-line flags, environment switches, start-up (tray, single instance)
  src/bridge.rs       The QML-facing `Backend` QObject (cxx-qt), event forwarding from the worker,
                      tray and quit handling, close-to-tray and autostart properties
  src/state.rs        The controller: device state, working configuration, edits, polling
  src/tray.rs         What the tray shows (icon text, thresholds, menu, tooltip). No Qt
  src/autostart.rs    The XDG autostart entry (write, remove, read state). No Qt
  src/fake.rs         Fake device for development (TUXMOUSE_GUI_FAKE)
  src/view.rs         Builds the JSON view models the QML pages read
  src/mouse_geom.rs   Geometry of the mouse preview on the Buttons page
  cpp/app.{h,cpp}     Application setup: style, QML import paths, the event loop (`tuxmouse_run_app`)
  cpp/tray.{h,cpp}    `TuxTray` QObject: the KStatusNotifierItem tray, the single-instance service,
                      and the offscreen tray-icon renderer
  qml/*.qml           Pages and components (Main.qml is the window)
```

Other logic modules (`action.rs`, `keycap.rs`, `macro_edit.rs`, `led.rs`, `theme.rs`, `settings.rs`,
`edits.rs`, `describe.rs`, `keys.rs`) are also Qt-free.

## Threading and event model

* **Qt main thread.** The Qt event loop runs the window, the tray and the QML pages. The `Backend`
  QObject is only touched here. It never blocks on hardware.
* **Device worker thread** (`tuxmouse_hal::worker`). It owns the open transport. It receives `Command`s
  over an `async_channel`, performs the blocking hidraw I/O, and sends `Event`s back.
* **Event forwarder thread** (`tuxmouse-events`, started in `bridge.rs`). It reads worker events with
  `recv_blocking`, and queues each one onto the Qt thread (`cxx_qt::Threading`). Events from a previous
  connection generation are dropped.
* **Hotplug thread.** It blocks on a udev monitor socket (`poll(2)`), and forwards `hidraw` add and
  remove events for supported VID/PIDs to the worker. It uses no CPU while idle.
* **Polling is done by Qt timers** in `Main.qml`, which send worker commands. Nothing else polls.
* **No background daemon.** The tray lives inside the app process. Closing the window hides the app to the
  tray when **Keep running in the system tray** is on and a tray host exists. Otherwise closing quits.

### Quit

Quit sends `Command::Shutdown` and waits, up to 2 s, for the worker's event channel to close. The channel
closes when the worker thread returns. `main.rs` calls `bridge::wait_for_worker` after the Qt event loop
ends and before `process::exit`. A worker that is stuck is given up on after the timeout.

## Key abstractions (tuxmouse-hal)

```rust
pub trait Transport: Send {
    fn set_feature(&mut self, data: &[u8]) -> Result<(), HalError>;      // data[0] = report id
    fn get_feature(&mut self, buf: &mut [u8]) -> Result<usize, HalError>; // buf[0] = report id
    fn read_input(&mut self, buf: &mut [u8], timeout_ms: i32) -> Result<usize, HalError>;
    fn describe(&self) -> String;
}

pub trait MouseDriver: Send {
    fn model(&self) -> &'static ModelInfo;          // name, VID/PIDs, button layout, capabilities
    fn connection(&self) -> ConnectionMode;         // wired or 2.4 GHz dongle
    fn read_config(&mut self) -> Result<DeviceConfig, HalError>;
    /// Read-modify-write; only blocks whose content changed are written.
    /// Onboard macros travel in `cfg.macros`; there is no separate macro call.
    fn write_config(&mut self, cfg: &DeviceConfig) -> Result<(), HalError>;
    fn read_status(&mut self) -> Result<DeviceStatus, HalError>; // battery, link, fw
    fn factory_reset(&mut self) -> Result<(), HalError>;

    fn set_experimental(&mut self, _enabled: bool) {}  // default no-op; allows macro writes
    #[doc(hidden)]
    fn set_fast_timing(&mut self, _fast: bool) {}       // default no-op; simulator/tests only
}
```

Drivers are found through a static table in `drivers/mod.rs`,
`static REGISTRY: [(&ModelInfo, DriverCtor); 1]`, read through `registry()`. Each entry pairs a
`ModelInfo` (which lists the USB IDs) with a constructor that takes the opened transport and the product
ID. New models are added by implementing `MouseDriver` and adding one entry.

`MockTransport` and `SimulatedM811` implement the device side of the protocol in memory. The full stack
(driver, worker, GUI or CLI) runs without hardware, with `--simulate` or `TUXMOUSE_SIMULATE=1`.

## Worker API (tuxmouse_hal::worker)

This is the only interface the GUI and the CLI use to reach the device.

```rust
pub enum Command {
    Refresh,                       // re-read config + status
    Apply(Box<DeviceConfig>),      // read-modify-write everything that changed
    FactoryReset,                  // opcode 0x40, only after explicit UI confirmation
    PollStatus,                    // battery / link; the GUI sends it every 30 s while the window is shown,
                                   // every 60 s while it is hidden, and every 5 s while the mouse is offline
    PollStage,                     // active DPI stage: one general-block read (~20 ms); the GUI sends it
                                   // every 1.5 s while the window is shown (the dongle sends no DPI notification)
    Shutdown,
}

pub enum Event {
    Connected { model: &'static ModelInfo, connection: ConnectionMode, devnode: PathBuf,
                simulated: bool },
    Disconnected,
    Offline,                       // dongle present, mouse asleep/off
    Config(Box<DeviceConfig>),
    Status(DeviceStatus),
    Busy(bool),                    // a transfer is in progress
    ActiveStage { current: usize },// 0-based index into DpiSettings.stages; sent once after each
                                   // connect/refresh/reset (after Busy(false)) and then only when it
                                   // changes on the device. PollStage never emits Config or Busy and is
                                   // silent when disconnected/offline. The GUI adopts it into its working
                                   // config's dpi.current, so a stale value is not counted as a user edit.
    Applied,
    Error(String),                 // human-readable, already includes remediation hints
}

pub struct WorkerHandle { pub commands: async_channel::Sender<Command>, pub events: async_channel::Receiver<Event> }
pub fn spawn(opts: WorkerOptions) -> Result<WorkerHandle, HalError>;
pub struct WorkerOptions {
    pub simulate: bool,      // simulator instead of hardware; also via env TUXMOUSE_SIMULATE=1
    pub experimental: bool,  // allow writes that are not hardware-verified (macros); off by default
}
```

The worker owns hotplug. It starts `HotplugMonitor`, opens the config interface of the first supported
device, and emits `Connected`, `Config` and `Status`. On removal it emits `Disconnected` and waits for the
next `Added`, which gives automatic reconnection.

## Tray and single instance

* **Tray item.** `cpp/tray.cpp` creates a KStatusNotifierItem with the id `io.github.tuxmouse.TuxMouse`,
  category Hardware. The standard built-in actions are off, so Quit always goes through the app's own
  quit path (asking Apply, Discard or Cancel when there are unsaved changes).
* **Icon.** The icon is drawn with QPainter at 16, 22, 24, 32, 48, 64 and 128 px. It is redrawn only when
  the glyph or the panel text colour changes, and follows light and dark panel changes.
* **Data flow.** `Backend::sync()` calls `sync_tray()`, which builds a `TrayView` from the controller state
  (`tray.rs`). The C++ function `tuxmouse_tray_update` is called only when the view has changed.
* **Actions back to Rust.** QML `Connections` on the tray's signals call backend methods:
  `changeAutostart`, `refreshAutostart` and `requestQuit`.
* **Single instance.** `KDBusService` with the Unique option. A second launch calls `secondInstance` in the
  first instance, which logs it and runs its show and raise path. On Wayland the raise uses the
  `XDG_ACTIVATION_TOKEN` from the launcher.
* **Start on login.** `autostart.rs` writes and removes
  `$XDG_CONFIG_HOME/autostart/io.github.tuxmouse.TuxMouse.desktop`. The entry includes the GNOME and KDE
  autostart keys and the icon. Whether autostart is on is read from the file. A file marked Hidden or
  disabled counts as off.

## Safety rules for hardware writes

* Only commands with protocol evidence (see `docs/PROTOCOL.md`) are ever sent.
* Firmware-update and bootloader commands are never implemented.
* Every config write is preceded by a successful read of the same block, and the write preserves unknown
  bytes verbatim (read-modify-write).
* All encoders validate ranges before producing bytes. Invalid input is an error, never clamped silently
  into a different command.

## Feature status labels

Every feature carries a `FeatureStatus`: `HardwareVerified`, `Implemented` (taken from the vendor software,
not yet tested on hardware), `Experimental`, or `Unsupported`. The GUI and the CLI show these labels.
