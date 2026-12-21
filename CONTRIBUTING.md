# Contributing to TuxMouse

Thank you for helping. TuxMouse talks to real hardware, so changes are reviewed for correctness
and for safety. Please read this page and [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) before you start.

## Ways to help

* **Report a bug.** Use the steps in [docs/TROUBLESHOOTING.md](docs/TROUBLESHOOTING.md#reporting-a-bug).
  Include `tuxmousectl info` and `tuxmousectl dump` output.
* **Test on hardware.** If you own an M811 RGB Pro, follow the steps in
  [docs/HARDWARE_SUPPORT.md](docs/HARDWARE_SUPPORT.md#verifying-on-new-hardware). Report what you
  observed, with the device, firmware id and connection.
* **Improve the docs.** Fixes to the README, the install guides and the protocol reference are
  welcome. Keep the evidence tags in `docs/PROTOCOL.md` accurate.
* **Send code.** See the workflow below.

## Platform

TuxMouse targets **Fedora 44** with **KDE Plasma (Wayland)** first, and X11 second. Only the Fedora RPM is
supported for now. Debian, Arch, AppImage and Flatpak packaging is parked in `packaging/future/`. Do not
change or build those files as part of a normal change. Build dependencies are in
[docs/INSTALL.md](docs/INSTALL.md).

## Workflow

1. Open an issue for large changes or changes to the protocol, so the approach can be agreed first.
2. Create a branch from the main branch. Keep each branch focused on one change.
3. Make the change, and add or update tests. Golden tests need fixtures captured from real
   hardware with `tuxmousectl probe /dev/hidrawN --save DIR` (see
   [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#golden-fixtures)), not invented bytes.
4. Run the checks:

   ```sh
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ```

   If you change the GUI, also check it headless with `QT_QPA_PLATFORM=offscreen` and `--simulate`, as
   described in [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#headless-gui-runs). Use a scratch
   `XDG_CONFIG_HOME`, so your own settings and autostart entry are not touched.

5. Update the documentation the change affects (see the list at the end of
   [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md#documentation)) and add a line to `CHANGELOG.md` under
   *Unreleased*.
6. Open a pull request. Describe what changed, why, and how you tested it. For changes that
   touch the protocol or the device, say what evidence supports them and what hardware, if any,
   you used.

## Commit messages

* Use a short summary line in the imperative mood, for example `Steady: reject colours outside the preset palette`.
* Add a body when the reason is not obvious from the diff. Mention any protocol evidence it relies on.

## Hardware safety rules

These rules protect people's mice and their settings. They are not optional.

* Only send device commands that are documented in [docs/PROTOCOL.md](docs/PROTOCOL.md) with an
  evidence tag. Do not add a new opcode without evidence and a review.
* Never send unknown opcodes, report 6, or the factory reset command in code paths that run
  without a user's explicit action.
* Always read a block before writing it, and preserve the bytes you do not understand.
* Validate input and refuse values the device cannot store. Do not clamp them silently.
* Do not add firmware-update or bootloader code.
* Tests must not open `/dev/hidraw*` or any USB device. Use the mock transport and the simulator.
* Do not run the GUI or `tuxmousectl` against a real mouse during development. Use `--simulate`, or the
  GUI's fake mode (`TUXMOUSE_GUI_FAKE`).
* Mark experimental features as Experimental, and keep them behind the experimental switch.

## Code style

* Run `cargo fmt --all`. Keep to the existing style.
* No new warnings. `cargo clippy --workspace --all-targets -- -D warnings` must pass.
* `tuxmouse-core` stays free of I/O and `unsafe`.
* Write error messages for users. Say what went wrong and what to do next.
* Keep comments accurate, and say when something is not verified on hardware.

## Licensing

TuxMouse is licensed under GPL-3.0-or-later. By contributing you agree that your contribution
is released under the same license.
