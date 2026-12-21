# TuxMouse — next push handoff

State at hand-off (2026-12-20): Qt 6 / QML / Kirigami GUI with system tray, live battery
tray icon, close-to-tray, start-on-login, single instance and live DPI-stage display, shipped
as a **Fedora RPM only** (`scripts/build-rpm.sh --nodeps`, installed and live-tested on the
owner's Fedora 44 / KDE Plasma Wayland machine with the 2.4 GHz dongle, firmware id `2911`).
Workspace: `cargo test --workspace` 230 passing, clippy/fmt clean. **Nothing is committed to
git yet** (owner's choice — ask before committing).

Hardware evidence lives in `docs/re/HARDWARE_VERIFICATION.md`; protocol spec in
`docs/PROTOCOL.md`; raw RE notes in `docs/re/PROTOCOL_FINDINGS.md`.

---

## 1. Lighting modes — reconcile with the real product (TOP PRIORITY, not started)

The owner reports the M811 RGB Pro is supposed to offer these lighting modes:

| Product mode | Description | Adjustable |
|---|---|---|
| Colorful Streaming / Wave | Cycles smoothly across multiple RGB colours | Brightness, transition speed |
| Steady / Full Lighted | Single solid colour | 7 preset colours, **custom RGB colour**, brightness |
| Breathing | Gently pulses on and off, shifting colours each cycle | Colour selection, brightness, pulse speed |
| Rainbow / Flash | Dynamic multi-colour cycling and flashing | Brightness, effect speed |
| Reactive / Go Without Trace | Lights up or trails in response to button clicks | Colour, brightness, speed |

What TuxMouse currently does (general block byte `0x3d` = mode, per-effect slots `0x3e..0x85`):

| Mode byte | Current TuxMouse name | Observed on hardware (no clicking during the test) | Status in code |
|---|---|---|---|
| 0 | Off | dark | offered, verified |
| 1 | Colorful Streaming | rainbow streaming | offered |
| 2 | Steady | solid colour; colour = **preset index** in low nibble of `0x40` (0 red, 1 green, 5 orange, 7 magenta seen) | offered |
| 3 | Breathing | pulses | offered |
| 4 | (Colorful Tail) | **nothing lit** | removed / refused |
| 5 | Neon | whole-mouse hue shift | offered |
| 6 | (Colorful Steady) | static single-colour gradient, bright front → dark rear; owner later said "does not work" | removed / refused |
| 7 | Flicker | flashing/blinking | offered |
| 8 | (Stars Twinkle) | **nothing lit** | removed / refused |
| 9 | (Wave) | **nothing lit** | removed / refused |

The names above came from the vendor's generic `text.xml` (10 strings shared across many
SinoWealth mice) and probably do not match this product.

### Hypotheses to test next
1. **Reactive / Go Without Trace is probably one (or more) of modes 4, 6, 8, 9.** During the
   hardware test nobody clicked while observing, and a reactive mode is dark or static until a
   button is pressed. Mode 6's "bright at the front, fading to the rear" looks like a frozen
   trail. Re-test 4, 6, 8, 9 **while clicking buttons** and note what lights up.
2. **Rainbow / Flash** is likely mode 7 (observed flashing) and/or mode 5 (hue cycling).
3. **Colorful Streaming / Wave** is mode 1; check whether mode 5 or 9 is the "Wave" variant.
4. **Steady custom RGB**: index 7 showed magenta, and bytes `0x41..0x43` appeared to be
   ignored. Test whether another index value (8..15) selects the custom RGB in `0x41..0x43`,
   and test the untested preset indices 2, 3, 4, 6 (expected blue, yellow, cyan, magenta).
5. **Breathing "colour selection"**: slot `0x44` (bri<<4 | speed), `0x45` (colour count),
   colours from `0x46`. Verify whether the count/colour list is honoured (e.g. 1 colour vs 7).
6. **Brightness/speed per mode**: only the mode switch was verified for most effects; verify
   each mode's speed and brightness nibbles actually change the light.

### How to test safely
- Use `tuxmousectl --experimental set lighting ...` for known modes. For raw mode bytes the
  owner approved a one-off guarded script before (read fresh block → validate → change one
  byte → write → read back). Re-create it under the scratchpad; never write bytes outside the
  LED area (`0x3d..0x85`) and always write `0x90 = 0xA5` (vendor marker).
- Always restore the original block afterwards and diff it against the fixture.
- Then: rename effects to the product names, re-enable the modes that turn out to be
  reactive (with a note that they light on clicks), update `info.rs` effect caps/statuses,
  the GUI preview animations (`crates/tuxmouse-gui/src/led.rs`), golden tests, docs, and
  `docs/re/HARDWARE_VERIFICATION.md`.

## 2. Underside "Mode" button = power off / on / eco switch (owner info, not started)

The owner reports the button on the underside is the **power Off / On / Eco mode** control,
not a programmable button. This almost certainly explains button-matrix slot 7, whose vendor
default is `50 06` ("Switch mode", `tc_msg31` in the vendor UI), previously shown in the GUI
as a dashed "Mode (underside)" chip and as an assignable button.

To do:
- **Stop offering slot 7 for reassignment**: remove its hotspot from the illustration
  (`crates/tuxmouse-gui/src/mouse_geom.rs`) and the "All buttons" list. Mark it non-assignable
  in `crates/tuxmouse-hal/src/drivers/m811/info.rs` (e.g. a `assignable: false` flag on
  `ButtonInfo`). The driver must keep preserving whatever code the device reports there
  (`50 06`), and never write a different value; the CLI `set button toprear|8` should refuse.
- **Report eco mode** in the header/Device page/tray tooltip if it can be detected. Unknown
  where the state lives. Candidates to check, read-only first:
  - general block bytes `0x86..0x8f` (currently unknown, preserved), byte `0x00`/`0x01`
    upper bits, and `0x90` — dump the block with `tuxmousectl probe` in On vs Eco mode and diff;
  - the battery/status replies (cmd `0x90`, `0x80`) in On vs Eco;
  - input report 7 notify events when toggling the switch (vendor handler types `0x40/0x41`
    = "profile/connection-mode switch", see findings §13.5) — capture while toggling.
  - Observable side effects of Eco (lighting off / lower polling?) via `tuxmouse probe`
    and the report-rate script.
- Update docs (`HARDWARE_SUPPORT.md`, `PROTOCOL.md`, README button list) accordingly.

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
- Button 7 (`50 06`, "Switch mode") is the underside power Off/On/Eco switch (see section 2).
- Per-application profile switching: rules are saved, no automatic switching yet.

## 5. Parked
- Debian/Ubuntu, Arch/CachyOS, AppImage and Flatpak packaging are parked in
  `packaging/future/` (still describe GTK dependencies). Revive only after the RPM is solid.
