# TuxMouse — next push handoff

State at hand-off (2026-12-22): Qt 6 / QML / Kirigami GUI with system tray, live battery
tray icon, close-to-tray, start-on-login, single instance and live DPI-stage display, shipped
as a **Fedora RPM only** (`scripts/build-rpm.sh --nodeps`, installed and live-tested on the
owner's Fedora 44 / KDE Plasma Wayland machine with the 2.4 GHz dongle, firmware id `2911`).
The lighting and mode-switch changes of 2026-12-22 are in the working tree and are not committed.

Hardware evidence lives in `docs/re/HARDWARE_VERIFICATION.md`; protocol spec in
`docs/PROTOCOL.md`; raw RE notes in `docs/re/PROTOCOL_FINDINGS.md`.

---

## 1. Lighting: still open

Done and recorded in `docs/re/HARDWARE_VERIFICATION.md` (2026-12-22): Steady takes any RGB
colour, Breathing takes one custom colour, Eco turns the lights off, and modes 4, 6, 8 and 9
draw nothing. The body lights cannot be given separate colours, and the wheel shows the
DPI stage colour.

Still open:

* **Mode 10 (`0x3d = 0a`)** was not observed. It ran in a timed pass the owner missed. Re-test it
  with the owner watching.
* **Breathing with several colours.** Only one custom colour is verified.
* **Flicker colours.** Mode 7 blinks, but its two colours at `0x7d`..`0x82` are not understood.
* **Detecting Eco in software.** Not investigated. The app cannot show Eco yet. Candidates, read-only
  first: general block bytes `0x86`..`0x8f`, the upper bits of `0x00` and `0x01`, and `0x90`;
  replies to commands `0x80` and `0x90`; input report 7 while the switch is toggled. Capture the
  block in On and Eco and diff it, with the owner present.

Thermal mode (the lights follow a CPU or GPU temperature sensor) was considered and declined by the
owner, because each change may wear the mouse's permanent memory. Do not build
it unless the owner asks again.

## 2. Mode switch (underside Off / On / Eco): done

The underside switch is not a button. Matrix position 8 (`50 06`, slot 7 zero-based) is hidden in
the app and the CLI. The driver keeps the code the device reports there on every write. Profiles
from earlier versions still load. Their value for that position is ignored, and the device value
is kept.

## 3. Verification still owed on the Qt build
- **Qt Apply path against the real mouse has not been exercised.** Riskiest path: press DPI+
  on the mouse, wait for the header chip/wheel to change, then change something unrelated in
  the GUI (polling rate or a side key) and Apply. Confirm the change lands **and the DPI stage
  does not snap back** (stale-base merge). Revert afterwards.
- Single instance: with TuxMouse hidden in the tray, launch it again from the menu: the
  existing window must come back, no second tray icon.
- Start on login: toggle on, check `~/.config/autostart/io.github.tuxmouse.TuxMouse.desktop`
  has `Exec=tuxmouse --minimized`, log out/in once, then turn it back off if not wanted.
- The tray contrast-halo fix landed after the first live test; glance at the tray icon on
  the owner's panel once more.

## 4. Known risks / limitations
- **Qt minor-version pin:** the binary depends on `libQt6Qml.so.6(Qt_6.11_PRIVATE_API)`
  (cxx-qt / qmlcachegen). A Qt 6.12 update on Fedora/Nobara will either be blocked by dnf or
  break TuxMouse; fix = rebuild and reinstall the RPM. Consider removing the private-API use.
- RPM builds use `--nodeps` locally because Rust is installed via rustup.
- Wired mode (PID `0x002E`) has never been probed (read-only `tuxmousectl probe` first).
- Factory reset (opcode `0x40`) and onboard macros (op `0x30`, experimental) are untested
  on hardware. Macro format is from static RE only.
- The mouse sends no input-report-7 notifications for DPI changes over the dongle; DPI is
  polled every 1.5 s while the window is visible.
- Media keys use the keyboard-path encoding (`21 00 <usage> 00`) because Linux ignores the
  vendor's consumer report (constant-flagged in the mouse's HID descriptor). Four keys
  (Media player, Email, My computer, Favorites) only work on Windows.
- Lighting settings are kept in the mouse. Each write may wear its permanent memory, and the
  endurance is unknown. Avoid automatic or repeated lighting writes. The app writes only when you apply
  an edit.
- Per-application profile switching: rules are saved, no automatic switching yet.

## 5. Parked
- Debian/Ubuntu, Arch/CachyOS, AppImage and Flatpak packaging are parked in
  `packaging/future/` (still describe GTK dependencies). Revive only after the RPM is solid.
