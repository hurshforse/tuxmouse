# Changelog

All notable changes to TuxMouse are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project uses
[semantic versioning](https://semver.org/).

## [Unreleased]

### Added

* Steady takes any RGB colour. The app has quick picks and a **Custom…** colour, and the CLI takes hex colours
  such as `--color '#ff286e'`.
* Breathing colours can be added and removed in the app, up to the mouse's limit of seven.
* A note on the Lighting page says that the lights stay off while the underside switch is on Eco.

### Changed

* The tray icon follows the mouse's battery, sleep and wake state four times faster: it is checked every 5 seconds
  while the window is hidden and every 3.75 seconds while it is shown.
* The log notes once that the mouse went offline instead of repeating it on every check.
* With `TUXMOUSE_SIMULATE=1` set, `tuxmousectl list`, `descriptor` and `probe` refuse to run, as they do with
  `--simulate`.
* The message for an unexpected reply from the mouse no longer claims that nothing was changed.
* `tuxmousectl set lighting --help` no longer lists `colorfulsteady`, which this model refuses. Lighting effects
  the model does not offer are refused with a plain message.
* Steady colour is read and written as an RGB value from the mouse's colour list. Brightness changes do not
  touch the colour. Profiles saved with a preset Steady colour still load and apply.
* Lighting colours that are not in the old preset list are no longer refused. Colour lists are limited only by
  what the mouse accepts.
* The mouse's underside power switch (Off / On / Eco) is no longer listed as a button. Its code is kept on every
  write, and profiles and the CLI cannot change it. The other buttons keep their numbers.
* Profile and settings files larger than 4 MiB are refused.
* Without an absolute HOME or XDG_CONFIG_HOME, nothing is saved; the shared /tmp/tuxmouse-config folder is
  no longer used.
* Deleting a profile in the app also removes the application rules that point to it.
* `tuxmousectl set lighting --color` with an empty value is an error instead of being ignored.

### Removed

* The underside mode switch from the mouse picture and the all-buttons list. The `set button 8`, `toprear` and
  `mode` CLI forms now refuse with a message that the position is the power and Eco switch and cannot be
  reassigned.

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
* Deleting, renaming or loading a profile by name no longer acts on a file that holds a different profile, and
  deleting leaves corrupt files in place.
* If reading the mouse's settings fails, also right after a factory reset, the app tries again by itself.
* After a write that only partly succeeded, setting a value back is written to the mouse instead of being skipped.
* Turning experimental features on or off with no mouse connected takes effect when one is plugged in.
* A macro with a pause of 256 ms (or other values the mouse rounds) can be edited again without re-reading
  the mouse.
* Saving settings keeps a symlinked settings.json as a link.

### Security

* Control characters in profile, macro and device names are not sent to the terminal by tuxmousectl, and the app
  shows markup in names as plain text.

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
