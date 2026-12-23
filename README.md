<p align="center">
  <img src="data/icons/io.github.tuxmouse.TuxMouse.svg" width="128" alt="TuxMouse logo">
</p>

# TuxMouse

TuxMouse is a native Linux configurator for the **Redragon M811 RGB Pro** gaming mouse. It
replaces the Windows-only vendor software. You can set DPI stages, polling rate, RGB lighting,
button mappings and onboard macros from the `tuxmouse` app, or from the `tuxmousectl` command
line tool.

The app is written in Rust with a Qt 6 and Kirigami user interface. It runs in the system tray,
shows the battery level in the tray icon, and can start on login.

TuxMouse is not affiliated with Redragon.

## Platform

TuxMouse currently ships as a **Fedora RPM only**. The primary target is Fedora 44 with KDE
Plasma on Wayland. X11 sessions are also expected to work.

Other distributions (Debian, Ubuntu, Arch, AppImage and Flatpak) are **not supported yet**. Their
packaging files are parked in `packaging/future/` and are not maintained.

## Supported device

| Connection | USB ID | Status |
|---|---|---|
| 2.4 GHz wireless dongle | `258a:002f` | Hardware verified (firmware id `2911`) |
| Wired USB | `258a:002e` | Implemented, not hardware tested |

The mouse must be awake and connected to the dongle for TuxMouse to read or change its settings.
If the dongle is present but the mouse is asleep or switched off, TuxMouse shows the mouse as
offline.

## Feature status

The labels below are the feature statuses from the model description in the code
(`crates/tuxmouse-hal/src/drivers/m811/info.rs`). The app and `tuxmousectl info` show the same labels.

| Feature | Status |
|---|---|
| Read configuration | Hardware verified |
| Battery level and charging state | Hardware verified |
| Link (online) status | Hardware verified |
| DPI stages and DPI stage colours | Hardware verified |
| Polling rate | Hardware verified (125 Hz and 1000 Hz measured; 250 Hz and 500 Hz are not yet measured) |
| Button mapping | Hardware verified |
| Lighting | Hardware verified |
| Factory reset | Implemented |
| Profile import and export | Implemented |
| Onboard macros | Experimental (off until you enable experimental features) |
| Per-application profiles | Experimental (rules are saved; automatic switching is not implemented yet) |

### Lighting effects

| Effect | Status |
|---|---|
| Off | Hardware verified |
| Colorful Streaming | Implemented |
| Steady (any colour) | Hardware verified |
| Breathing | Implemented (one custom colour verified) |
| Neon | Implemented |
| Flicker | Implemented |
| Colorful Steady | Not offered in the app (the firmware draws nothing for it; `tuxmousectl` refuses it) |
| Colorful Tail, Stars Twinkle, Wave | Unsupported (the firmware lights nothing for these) |

Each effect that is marked Implemented has been seen rendering on hardware, but its speed,
brightness, direction and colour parameters have not all been tested.

### Notes about this mouse

* The wheel LED shows the colour of the active DPI stage. It is not a lighting effect.
* Media keys work on Linux when they are sent as keyboard keys (volume, play, stop, next, previous
  and similar). Media player, Email, My computer and Web favorites only work on Windows, because of
  a firmware quirk. TuxMouse warns you when you pick one of them.
* Steady takes any colour. It applies to the side keys, logo and rear strip together: they
  cannot be given separate colours. The wheel shows the active DPI stage colour.
* The underside switch has Off, On and Eco positions. Eco turns all the lights off, whatever the
  lighting settings are. The switch is not a button, so TuxMouse does not list it.

## Screenshots

Screenshots are in [`docs/screenshots/`](docs/screenshots/).

| Buttons | Lighting |
|---|---|
| ![Buttons page](docs/screenshots/buttons-dark.png) | ![Lighting page](docs/screenshots/lighting-dark.png) |

| Performance | Device |
|---|---|
| ![Performance page](docs/screenshots/performance-dark.png) | ![Device page](docs/screenshots/device-dark.png) |

Tray icon states, at 22 px and 64 px on light and dark panels:

![Tray icon states](docs/screenshots/tray-states.png)

## Install

Full instructions, including build dependencies and the udev rule, are in
[`docs/INSTALL.md`](docs/INSTALL.md).

* **Fedora RPM:** `scripts/build-rpm.sh --vendor` builds an RPM into `dist/`. Install it with
  `sudo dnf install ./dist/tuxmouse-*.rpm`. This is the recommended way to install. Use
  `scripts/build-rpm.sh --vendor --nodeps` if Rust comes from rustup. Then replug the mouse.
* **From source on Fedora:** install the build dependencies, then `make build` and `sudo make install`.

```sh
sudo dnf install make cargo gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtsvg-devel \
    kf6-kirigami-devel kf6-kirigami-addons kf6-kstatusnotifieritem-devel kf6-kdbusaddons-devel \
    systemd-devel
make build
sudo make install
```

## Udev rule

TuxMouse talks to the mouse through the `hidraw` interface. The rule in
`data/udev/70-tuxmouse.rules` gives the logged-in user access to it. Packages install the rule
automatically. From a source checkout, run the helper, which asks for sudo itself:

```sh
scripts/install-udev.sh
```

Then unplug and replug the mouse or dongle. If it still shows "Permission denied", see
[`docs/TROUBLESHOOTING.md`](docs/TROUBLESHOOTING.md).

## Using the app

Start `tuxmouse` from the application menu or from a terminal. Without hardware, try the simulator:

```sh
tuxmouse --simulate
```

### System tray

TuxMouse puts an icon in the system tray. The icon shows the battery percentage, and the amber and
red thresholds warn when the battery is low.

* Left click the icon to show or hide the window.
* The tray menu has Show or Hide, Start on login, and Quit.
* With **Keep running in the system tray** on (General section of the Device page), closing the
  window hides it to the tray instead of quitting. Unsaved edits stay in memory.
* With **Start on login** on, TuxMouse starts when you log in. If **Start hidden in the tray** is
  also on, it starts with only the tray icon (the login entry runs `tuxmouse --minimized`).
* Only one instance runs per session. A second launch brings the first window forward.

The tray needs a tray host. On KDE Plasma this is the built-in system tray. On GNOME you need the
AppIndicator (or KStatusNotifierItem) extension. Without a tray host, closing the window quits the app.

## Command line

```sh
tuxmousectl list                                  # supported devices, hidraw nodes and access
tuxmousectl info                                  # model, connection, firmware id, battery, features
tuxmousectl dump                                  # full decoded configuration
tuxmousectl set dpi --stages 800,1600,3200 --current 2
tuxmousectl set polling 500
tuxmousectl set lighting steady --color orange
tuxmousectl set lighting steady --color '#ff286e' # any hex colour
tuxmousectl set button side1 media:volup
tuxmousectl export my-profile.json                # save the configuration to a file
tuxmousectl import my-profile.json                # load it back onto the mouse
```

Every change is shown first and asks for confirmation. Use `-y` in scripts. The model commands
(`info`, `dump`, `set`, `export`, `import`, `reset`) accept `--simulate` to run against the built-in
simulated mouse. `list`, `descriptor` and `probe` always read the real device nodes. See
`tuxmousectl --help` and `tuxmousectl <command> --help` for every option.

## Safety

TuxMouse is designed to change only what you ask for:

* It only sends command opcodes that are documented in [`docs/PROTOCOL.md`](docs/PROTOCOL.md) and
  enforced in code.
* Every configuration write is read-modify-write. TuxMouse reads the block first, changes only the
  fields you edited, and keeps every other byte.
* It never sends firmware-update or bootloader commands. Factory reset is the only destructive
  command, and it runs only after you confirm.
* Features whose wire format is not understood (onboard macros) are marked Experimental and are off
  until you opt in. Lighting modes that draw nothing on the mouse (Colorful Steady and others) are refused.

## Documentation

* [Installation](docs/INSTALL.md)
* [Troubleshooting](docs/TROUBLESHOOTING.md)
* [Hardware support](docs/HARDWARE_SUPPORT.md)
* [Protocol reference](docs/PROTOCOL.md)
* [Architecture](docs/ARCHITECTURE.md)
* [Development](docs/DEVELOPMENT.md) and [Contributing](CONTRIBUTING.md)
* [Changelog](CHANGELOG.md)

## License

TuxMouse is free software under the **GNU General Public License v3.0 or later**
(GPL-3.0-or-later). See [`LICENSE`](LICENSE).
