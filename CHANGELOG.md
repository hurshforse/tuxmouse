# Changelog

All notable changes to TuxMouse are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/).

## [Unreleased]

### Changed

* With `TUXMOUSE_SIMULATE=1` set, `tuxmousectl list`, `descriptor` and `probe` refuse to run, as they do with
  `--simulate`.
* The message for an unexpected reply from the mouse no longer claims that nothing was changed.
* `tuxmousectl set lighting --help` no longer lists `colorfulsteady`, which this model refuses. Lighting effects
  the model does not offer are refused with a plain message.

### Fixed

* Unplugging the mouse keeps unsaved edits in memory instead of discarding them. **Retry** and **Try the
  Simulator** keep them too.
* `tuxmousectl` honours `TUXMOUSE_SIMULATE=1`. Before, the variable was ignored and commands reached the real
  mouse.
* Saving a profile never overwrites a file that cannot be read or that holds a different profile. Profile files
  copied in by hand no longer create duplicate profile names.
* An unparseable `settings.json` is kept as `settings.json.bad` (then `.bad-2` and so on) before it is replaced.
  A failed settings save shows a message.
* Key specs: keypad symbols bind the right key (`keypad-` is Keypad minus, `keypad/` is Keypad divide). The new
  names `keypadplus`, `keypadminus`, `keypadmultiply` and `keypaddivide` work. Empty keys such as `key:ctrl++`
  and extra `:` fields are errors instead of being ignored.
* Choosing the current Type or Playback of a button again no longer resets its settings. Choosing another button
  cancels a key recording in progress.
* Removing macros in the app says that the mouse keeps its trailing macro slots, instead of reporting success.
* The default profile is not loaded over the mouse's settings after Retry or after toggling experimental features.
  It still loads when the mouse connects.
* A DPI lock value outside the mouse's range is refused before the confirmation prompt.
* USB stalls are retried. A mouse that fails right after connecting is tried once and no longer causes endless
  reconnects. A restarted worker waits for the previous one to finish before it opens the mouse.
* Errors after a write has started say that the mouse may be partly updated, and to read it again.
* `tuxmousectl export` notes when macros were not read (experimental features are off), and warns about buttons
  that run a macro the file does not contain.
* Start on login works when it is turned on after a package upgrade, while the app is running.
* The mouse drawing shows the shading on its buttons and thumb rest, which a script error had hidden.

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
