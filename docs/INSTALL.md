# Installing TuxMouse

TuxMouse has two programs: `tuxmouse` (the Qt 6 and Kirigami app) and `tuxmousectl` (the command
line tool). Both need the udev rule to reach the mouse without root. This page covers the
supported platform, build dependencies, building from source, installing with `make`, the RPM
build, and uninstalling.

## Supported platform

* **Fedora 44**, with **KDE Plasma on Wayland** as the primary target. X11 sessions are also
  expected to work.
* **Other distributions are not supported yet.** Debian, Ubuntu, Arch, AppImage and Flatpak
  packaging is parked in `packaging/future/`. Do not use those files; they are not maintained.

## Requirements

* **Rust 1.85 or newer** (the project uses edition 2024). Check with `rustc --version`. Fedora 44
  ships a suitable toolchain. If `dnf` gives you an older one, use [rustup](https://rustup.rs).
* **Qt 6** (Base, Declarative, SVG), **Kirigami** development files and the **Kirigami Addons** runtime package (`kf6-kirigami-addons`).
* **KDE Frameworks 6** development files for the tray and single instance:
  KStatusNotifierItem and KDBusAddons.
* **systemd** development files (libudev) and a C++ compiler.
* `qmake6` on your `PATH`. The Qt build of the GUI uses it through cxx-qt.

## Build dependencies

### Fedora

```sh
sudo dnf install cargo gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel qt6-qtsvg-devel \
    kf6-kirigami-devel kf6-kirigami-addons kf6-kstatusnotifieritem-devel kf6-kdbusaddons-devel \
    systemd-devel
```

To run the tests and the packaging script you also need `make`, `pkgconf-pkg-config`,
`desktop-file-utils`, `libappstream-glib`, `appstream`, `rpm-build`, `systemd-rpm-macros` and `tar`.

The GUI headers for KStatusNotifierItem and KDBusAddons are found under
`/usr/include/KF6/`. If they are installed somewhere else, set `KF6_INCLUDE_DIR` (and `KF6_LIB_DIR`
for the library path) before building.

## Runtime requirements

The RPM pulls in the runtime libraries automatically. For a manual install, the app needs the Qt 6
and Kirigami runtime libraries and `kf6-kstatusnotifieritem` and `kf6-kdbusaddons`. For the tray
icon you need a tray host: the Plasma system tray works out of the box. See
[TROUBLESHOOTING.md](TROUBLESHOOTING.md#tray-icon-is-missing).

## Build from source

From a checkout of the repository:

```sh
make build
```

This runs `cargo build --release` (with `--locked` when `Cargo.lock` is present). The binaries are
written to `target/release/tuxmouse` and `target/release/tuxmousectl`. The workspace tests run with
`cargo test --workspace`.

You can also run the programs from the build tree:

```sh
cargo run -p tuxmouse-cli -- --help   # tuxmousectl
cargo run -p tuxmouse-gui             # tuxmouse
```

`cargo run -p tuxmouse-gui` opens a window on your desktop and uses real hardware when it can. Use
`--simulate` to avoid the device (see [DEVELOPMENT.md](DEVELOPMENT.md#running-without-hardware)).

## Install with make

`make install` copies the binaries, desktop entry, AppStream metadata, icons, the udev rule,
documentation and the license. It requires `make build` to have run first.

```sh
make build
sudo make install
```

The default prefix is `/usr/local`, and the udev rule goes to `/usr/local/lib/udev/rules.d/`. To
install under `/usr` instead:

```sh
make build PREFIX=/usr
sudo make install PREFIX=/usr
```

Variables you can override: `PREFIX`, `BINDIR`, `DATADIR`, `UDEVDIR`, `DOCDIR`, `LICENSEDIR`,
`CARGO`, `CARGO_FLAGS`, `DESTDIR` (for staging a package).

After installing, apply the udev rule. Either run this as root:

```sh
sudo make udev-reload
```

or unplug and replug the mouse or dongle. Then check access with `tuxmousectl list` (see
[TROUBLESHOOTING.md](TROUBLESHOOTING.md#permission-denied) if access is still denied).

Validate the desktop and AppStream files with `make check-data` (needs `desktop-file-utils` and
`appstream`).

### Uninstall

```sh
sudo make uninstall
```

This removes the files that `make install` copied, using the same variables. Settings and profiles
in your home directory are kept (see [Where files live](#where-files-live)).

## Install the udev rule without make

The rule `data/udev/70-tuxmouse.rules` grants the logged-in seat user access to the mouse's
`hidraw` nodes (`uaccess`). To install it into `/etc/udev/rules.d/` and reload udev:

```sh
scripts/install-udev.sh
```

The script uses `sudo` itself when it is not already root. It is safe to run more than once. It
needs systemd-logind. On a system without a seat, see the comment at the top of the rule file.

## RPM (Fedora)

The RPM is the supported way to install TuxMouse.

```sh
scripts/build-rpm.sh          # uses the working tree
scripts/build-rpm.sh --vendor # also bundles `cargo vendor` crates for offline builds
scripts/build-rpm.sh --nodeps # skip the BuildRequires check, for a Rust toolchain from rustup
```

The script builds the RPM with `rpmbuild` from `packaging/rpm/tuxmouse.spec` and copies it to
`dist/`. Without `--nodeps`, `rpmbuild` needs every `BuildRequires` package installed, including the
`rust` and `cargo` RPMs. Install the result with:

```sh
sudo dnf install ./dist/tuxmouse-*.rpm
```

Then unplug and replug the mouse or dongle (or run
`sudo udevadm trigger --subsystem-match=hidraw --action=change`) and check access with
`tuxmousectl list`. The package also runs that trigger when it is installed, but a replug is the
reliable way to apply the rule to a device that is already plugged in.

**Qt version:** the binary links against a private Qt 6.11 symbol
(`libQt6Qml.so.6(Qt_6.11_PRIVATE_API)`), so the package needs that exact Qt minor version. After
a Fedora update to a new Qt minor version (for example 6.12), rebuild the RPM with
`scripts/build-rpm.sh`.

## Where files live

| What | Location |
|---|---|
| Binaries | `$BINDIR` (`/usr/local/bin` by default) |
| Desktop entry, icons, AppStream data | under `$DATADIR` |
| udev rule | `$UDEVDIR` (`/usr/local/lib/udev/rules.d` by default) |
| Settings | `$XDG_CONFIG_HOME/tuxmouse/settings.json` (or `~/.config/tuxmouse/settings.json`) |
| Saved profiles | `$XDG_CONFIG_HOME/tuxmouse/profiles/<name>.json` |
| Start on login entry | `$XDG_CONFIG_HOME/autostart/io.github.tuxmouse.TuxMouse.desktop` (written and removed by the app) |

Uninstalling does not remove your settings or profiles. Delete `~/.config/tuxmouse` to remove them.
The start on login entry is removed when you turn **Start on login** off in the app.
