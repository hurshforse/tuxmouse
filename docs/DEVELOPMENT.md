# Development guide

This guide is for people who build, test or extend TuxMouse. For the design, read
[ARCHITECTURE.md](ARCHITECTURE.md) first. For the protocol, read [PROTOCOL.md](PROTOCOL.md).

## Workspace

| Crate | Binary | Role |
|---|---|---|
| `tuxmouse-core` | none | Data model, capabilities, validation, profiles, key names. No I/O and no `unsafe`. |
| `tuxmouse-hal` | none | Hardware access: hidraw transport, discovery, hotplug, the M811 driver, the simulator and the worker thread. |
| `tuxmouse-cli` | `tuxmousectl` | Diagnostics and scripted configuration. |
| `tuxmouse-gui` | `tuxmouse` | Qt 6, Kirigami and QML app, built with cxx-qt 0.10. Includes the tray (C++ in `cpp/`). |

The workspace requires Rust 1.85 (edition 2024). Build dependencies are listed in
[INSTALL.md](INSTALL.md).

## Build the GUI

The GUI is a cxx-qt build. Its `build.rs` does the following:

* compiles every `qml/*.qml` file into the `io.github.tuxmouse` QML module and the `qml/resources.qrc`
  resources;
* builds the Qt modules Gui, Widgets, Quick, QuickControls2 and DBus, plus `src/bridge.rs`, `cpp/app.cpp`
  and the tray in `cpp/tray.{h,cpp}`;
* adds the KDE Frameworks 6 header directories for KStatusNotifierItem and KDBusAddons, and links the
  `KF6StatusNotifierItem` and `KF6DBusAddons` libraries.

Requirements:

* `qmake6` on `PATH`. cxx-qt uses it to find Qt 6.
* The Qt, Kirigami and KF6 development packages listed in [INSTALL.md](INSTALL.md).
* `KF6_INCLUDE_DIR` (the directory that contains `KStatusNotifierItem` and `KDBusAddons`) and
  `KF6_LIB_DIR` (the library directory) override where `build.rs` looks. Use them when KF6 is not in
  `/usr/include/KF6` or `/usr/local/include/KF6`.

If the KStatusNotifierItem headers are not found, the build stops with a message that names the Fedora
packages to install.

## Build and check

```sh
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
```

CI runs the same checks with `--locked`. Keep all of them green before you submit a change. The desktop
entry and AppStream data can be validated with `make check-data`, which needs `desktop-file-utils` and
`appstream`.

## Running without hardware

### Simulated mouse

The simulator is `SimulatedM811` in `crates/tuxmouse-hal/src/sim.rs`. It models the M811 device side
of the protocol in memory. Reads and writes go through the same driver and worker code as real hardware.

| How | Effect |
|---|---|
| `tuxmouse --simulate` | The GUI uses the simulated mouse |
| `TUXMOUSE_SIMULATE=1` | The same, from the environment (the value must be exactly `1`) |
| `tuxmousectl --simulate <command>` | The CLI uses the simulated mouse for that one invocation |

The simulator's state lives for one invocation of `tuxmousectl`. A `set` command does not persist into
the next one.

Quick checks:

```sh
cargo run -q -p tuxmouse-cli -- --simulate info
cargo run -q -p tuxmouse-cli -- --simulate -y set dpi --stages 800,1600,3200 --current 2
cargo run -q -p tuxmouse-cli -- --simulate dump
```

`tuxmousectl list`, `descriptor` and `probe` always use real hidraw nodes and do not use the simulator.

### Headless GUI runs

Run the GUI headless with Qt's offscreen platform. Keep the runs away from your desktop and your real
settings, and use a separate config directory:

```sh
export XDG_CONFIG_HOME=/tmp/tuxmouse-dev-config   # any scratch directory
QT_QPA_PLATFORM=offscreen TUXMOUSE_SIMULATE=1 cargo run -p tuxmouse-gui
```

Screenshot runs grab every page in light and dark, then quit:

```sh
QT_QPA_PLATFORM=offscreen TUXMOUSE_SIMULATE=1 cargo run -p tuxmouse-gui -- --screenshot DIR
```

Each page is written as `DIR/qt_<page>_<theme>.png`. Screenshot runs never create the tray item or the
D-Bus service.

Tray icon images need no display and no device:

```sh
QT_QPA_PLATFORM=offscreen cargo run -p tuxmouse-gui -- --render-tray-icons DIR
```

This writes `DIR/tray_<state>_<size>_<theme>.png` files and a `tray_sheet.png` contact sheet, then exits.
The states come from `tray::sample_views` in `crates/tuxmouse-gui/src/tray.rs`.

Do not run the GUI or `tuxmousectl` without `--simulate` or a fake mode on a machine that has the mouse
connected. See the hardware rules below.

### GUI development variables

These variables are for development only. They do not change normal use.

| Variable | Values | Effect |
|---|---|---|
| `TUXMOUSE_GUI_FAKE` | `1`, `nodevice`, `permission` | No worker. Injects a fake connected M811. `nodevice` and `permission` start on the no-device page or on a permission error, for the first connection only. Any value other than empty or `0` enables fake mode, and fake mode implies simulation. |
| `TUXMOUSE_GUI_DEMO` | `1` | Adds sample macros and button remaps. Only has an effect in fake mode. |
| `TUXMOUSE_GUI_BUTTON` | a button index (0 is the Left button) | Preselects that button on the Buttons page. |
| `TUXMOUSE_GUI_PAGE` | `buttons`, `performance`, `lighting`, `macros`, `profiles`, `device` | Opens this page first. |
| `TUXMOUSE_GUI_SIZE` | `<width>x<height>` | Initial window size. |
| `TUXMOUSE_GUI_SCREENSHOT` | a directory | Same as `--screenshot DIR`. |
| `TUXMOUSE_GUI_NO_TRAY` | `1` | No tray item and no single-instance service. |
| `TUXMOUSE_GUI_UNIQUE` | `1` | Enables the single-instance service in simulator and fake mode too. It is normally used only for instances that could open hardware. |

Example, for a screenshot of the Lighting page at a phone-sized window:

```sh
QT_QPA_PLATFORM=offscreen TUXMOUSE_GUI_FAKE=1 TUXMOUSE_GUI_PAGE=lighting TUXMOUSE_GUI_SIZE=400x800 \
    cargo run -p tuxmouse-gui
```

Command-line options of `tuxmouse`: `--minimized`, `--simulate`, `--debug`, `--screenshot <dir>` and
`--render-tray-icons <dir>`. `tuxmouse --help` lists the first three.

`TUXMOUSE_GUI_FAKE` is the GUI's own fake device. It does not reach `tuxmousectl`.

### Testing the tray and single instance

The tray needs a session bus with a tray host, and the single-instance service needs a session D-Bus.
To test them without touching your desktop, start a private bus and run the instances on it:

```sh
dbus-run-session -- sh -c 'QT_QPA_PLATFORM=offscreen TUXMOUSE_GUI_UNIQUE=1 TUXMOUSE_SIMULATE=1 cargo run -p tuxmouse-gui'
```

Start a second copy in the same private bus to check that it exits and the first one reports the
activation. Set `QT_FORCE_STDERR_LOGGING=1` to see the log line in a terminal.

## Logging and tracing

| Setting | Effect |
|---|---|
| `tuxmouse --debug` | Verbose logging in the app |
| `tuxmousectl -v` | Verbose logging in the CLI |
| `RUST_LOG=<filter>` | Standard `env_logger` filters, such as `RUST_LOG=trace` |
| `TUXMOUSE_TRACE_HID=1` | Logs every feature report at the `trace` level. Use with `RUST_LOG=trace` |
| `QT_FORCE_STDERR_LOGGING=1` | Sends Qt's log messages to stderr, even when stderr is not a terminal |

## Tests

Tests run without hardware. They never open a `/dev/hidraw*` node.

| Location | What it covers |
|---|---|
| Unit tests in `crates/tuxmouse-core/src/*.rs` | Model, validation, key names, profiles, store, descriptions. Includes the settings back-compat tests for `close_to_tray` and `tray_notice_shown` |
| `crates/tuxmouse-hal/src/**/*.rs` (unit tests) | Codecs, driver logic, discovery helpers |
| `crates/tuxmouse-hal/tests/m811_golden.rs` | Decodes the captured dongle fixtures and checks encoder output against them |
| `crates/tuxmouse-hal/tests/m811_driver.rs` | Driver behaviour over `MockTransport` and the simulator, including devices that ignore writes or change state |
| `crates/tuxmouse-hal/tests/worker_sim.rs` | The worker end to end in simulate mode, with no udev and no hardware |
| `crates/tuxmouse-cli/tests/cli.rs` | The `tuxmousectl` commands against the simulator |
| `crates/tuxmouse-gui/src/**/*.rs` (unit tests) | GUI helpers, the mouse preview, the tray view logic (`tray.rs`) and the autostart entry (`autostart.rs`, using a temporary `XDG_CONFIG_HOME`) |

### Golden fixtures

`crates/tuxmouse-hal/tests/fixtures/` holds hex dumps of real dongle replies:
`m811_002f_psd.hex`, `m811_002f_online.hex`, `m811_002f_battery.hex`, `m811_002f_general.hex` and
`m811_002f_matrix.hex`. Golden tests check that the decoder reads them as the hardware values, and
that the encoder only changes the bytes it should.

When you add a fixture, capture it with the read-only probe on real hardware:

```sh
tuxmousectl probe /dev/hidrawN --macros --save DIR
```

Replace `DIR` with a directory of your choice, and check the files before you commit them.

## Adding a new mouse model

Only the M811 is implemented. The steps below describe how a second model would be added.

1. **Describe the model.** In `crates/tuxmouse-core/src/caps.rs` and `model.rs`, `ModelInfo` and its
   related types describe the buttons, DPI limits, polling rates, lighting limits, effects, features
   and notes. Use the existing `EffectCaps` and `FeatureStatus` values. Validation rules belong in
   `validate.rs`.
2. **Create the driver module.** Add `crates/tuxmouse-hal/src/drivers/<model>/` with:
   * `info.rs`, a `static` `ModelInfo` (see `drivers/m811/info.rs`);
   * `codec.rs`, which encodes and decodes the device's blocks and rejects out-of-range input instead of
     clamping it;
   * `mod.rs`, which implements `MouseDriver` and provides
     `pub fn new_boxed(transport: Box<dyn Transport>, pid: u16) -> Result<Box<dyn MouseDriver>, HalError>`.
   Copy the command allowlist pattern from `drivers/m811/mod.rs`. Only opcodes with protocol evidence may
   be sent.
3. **Register the model.** Add an entry to `REGISTRY` in `crates/tuxmouse-hal/src/drivers/mod.rs` and
   update the array length. The worker builds its list of supported USB IDs from this registry.
4. **Simulate it.** Add a simulator next to `SimulatedM811` in `sim.rs` (it implements `DeviceSim`). Then
   extend the simulate paths, which still hard-code the M811 dongle: `worker::spawn` in
   `crates/tuxmouse-hal/src/worker.rs` and the simulated session in `crates/tuxmouse-cli/src/session.rs`.
   Until then, `--simulate` only produces an M811.
5. **Capture fixtures and write golden tests.** Follow the golden fixture steps above.
6. **Document it.** Add notes to `PROTOCOL.md` and a section to `HARDWARE_SUPPORT.md`, with the same
   evidence tags, and update the README feature table.

## Hardware safety rules

Automated tests do not use hardware, so every write path must be safe by construction.

* Only send commands that appear in [PROTOCOL.md](PROTOCOL.md) with an evidence tag. Never send unknown
  opcodes, report 6, or the factory reset opcode, except where the user asked for it.
* Read a block before writing it. Patch only the fields you intend to change, and keep every other byte.
* Validate input before encoding. Reject values the device cannot store. Do not clamp them into a
  different command or value.
* Do not write macro slots, raw matrix codes or other unobserved data without a read-back that confirms
  their layout.
* Keep experimental features behind the experimental switch.
* Never open a `/dev/hidraw*` node from a test, a script or a development run of the GUI or the CLI on a
  machine with the mouse attached. Use mocks, the simulator, or a fake mode.

## Code style

* Format with `cargo fmt --all`. CI rejects unformatted code.
* No warnings: `cargo clippy --workspace --all-targets -- -D warnings`.
* `tuxmouse-core` has no I/O and no `unsafe`. Keep it that way.
* Keep the GUI logic (`state.rs`, `tray.rs`, `autostart.rs` and similar) free of Qt where possible. Qt code
  belongs in `bridge.rs`, `cpp/` and `qml/`.
* Errors that reach users must read well and say what to do next. Put the remediation hint in the message.
* Keep comments accurate. Mark uncertain protocol details as such, with the evidence tag used in `PROTOCOL.md`.

## Documentation

* `docs/ARCHITECTURE.md` describes the design. Update it when a boundary changes.
* `docs/PROTOCOL.md` is the protocol reference. `docs/re/PROTOCOL_FINDINGS.md` is frozen static analysis.
  New hardware results are appended to `docs/re/HARDWARE_VERIFICATION.md`, and `PROTOCOL.md` is then
  updated to match, with the evidence tag.
* `docs/HARDWARE_SUPPORT.md` and the README feature table must agree with the `ModelInfo` feature statuses.
* `CHANGELOG.md` records user-visible changes under *Unreleased*.
* Packaging: only the Fedora RPM is supported. Do not change the Debian, Arch, AppImage or Flatpak files
  in `packaging/future/` unless you are working on that packaging again.
