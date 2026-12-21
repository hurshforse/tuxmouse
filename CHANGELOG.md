# Changelog

All notable changes to TuxMouse are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/).

## [0.1.0] - 2026-12-20

First release, for Fedora 44. TuxMouse configures the Redragon M811 RGB Pro on Linux, from the `tuxmouse` Qt app
and the `tuxmousectl` command line tool.

### Added

* Qt 6 and Kirigami app with the Buttons, Performance, Lighting, Macros, Profiles and Device pages, light and dark
  themes, and a mouse preview that shows the DPI stage colour and the lighting effect.
* System tray icon with the battery level drawn in it. Left click shows or hides the window. The menu has
  Show or Hide, Start on login, and Quit.
* Close to tray: with **Keep running in the system tray** on, closing the window hides it to the tray. Unsaved
  edits stay in memory, and a one-time notice explains this.
* Start on login (`$XDG_CONFIG_HOME/autostart/io.github.tuxmouse.TuxMouse.desktop`), and **Start hidden in the
  tray** (`tuxmouse --minimized`).
* Single instance per session. A second launch brings the first window forward.
* `tuxmouse --minimized`, `--render-tray-icons DIR` and the `TUXMOUSE_GUI_NO_TRAY` and `TUXMOUSE_GUI_UNIQUE`
  development switches.
* `tuxmousectl` with `list`, `descriptor`, `probe`, `info`, `dump`, `set` (`dpi`, `polling`, `lighting`,
  `button`), `export`, `import` and `reset`.
* Support for the Redragon M811 RGB Pro over the 2.4 GHz dongle (`258a:002f`), tested on hardware with firmware
  id `2911`. The wired connection (`258a:002e`) is implemented but not tested.
* DPI stages with per-stage colours, and polling rates of 125, 250, 500 and 1000 Hz.
* Lighting effects: Off, Colorful Streaming, Steady (seven preset colours), Breathing, Neon and Flicker.
* Button mapping for mouse buttons, keyboard combinations, the DPI keys, media keys, repeat-click and fire-key
  actions.
* Media keys that work on Linux, sent through the keyboard path. Media player, Email, My computer and Web
  favorites are marked as Windows only, with a warning in the app and the CLI.
* Feature status labels (Hardware verified, Implemented, Experimental, Unsupported) shown in the app and in
  `tuxmousectl info`.
* Automatic detection and reconnection when the mouse or dongle is plugged in or removed, and an offline state
  when the mouse is asleep.
* Read-modify-write configuration writes that keep the bytes TuxMouse does not understand, and read-back
  verification after each write.
* A simulated mouse (`--simulate`, `TUXMOUSE_SIMULATE=1`) for development and testing without hardware.
* An experimental features switch (main menu in the app, `--experimental` in the CLI) for onboard macros.
* Udev rule that grants the logged-in user access to the mouse's `hidraw` nodes.
* Packaging is Fedora only: `make install` and an RPM built with `scripts/build-rpm.sh`. The Debian, Arch,
  AppImage and Flatpak files are parked in `packaging/future/` and are not supported yet.
* Quit waits up to 2 seconds for the device worker to finish, so an in-progress write is not cut off.
* The mouse's DPI stage is polled every 1.5 seconds while the window is shown. Battery status is polled every
  30 seconds while shown, every 60 seconds while hidden, and every 5 seconds while the mouse is offline.
* Documentation: installation, troubleshooting, hardware support, protocol reference, architecture and development
  guide.

### Known issues

* The tray has not been tested on a live Plasma panel. Icon clicks, the menu, the close notice and redrawing on
  a theme change were checked only in headless runs.
* **Keep running in the system tray** can be switched on wherever the tray item exists, even when no tray host
  shows it. Without a tray host, closing quits.
* At 16 px the `%` sign is dropped from the tray icon, and the charging bolt is barely visible.
* Colorful Steady is not offered in the app. `tuxmousectl` lists it as experimental in its help, but refuses it.
* The RPM depends on the exact Qt minor version it was built against (`Qt_6.11_PRIVATE_API`). Rebuild it after
  a Qt minor update.
* Macros are experimental. Their wire format is not fully verified on hardware.
* Factory reset, profile import and export are implemented but not tested on hardware.
* Steady magenta is written as preset index 7, which was observed as magenta on hardware. Index 6 is untested.
* Colorful Tail, Stars Twinkle, Wave and Colorful Steady are not offered. The firmware lights nothing for them.
* The Windows-only media keys do nothing on Linux.
