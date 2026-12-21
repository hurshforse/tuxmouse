# Hardware support

This page lists what has been verified on real Redragon M811 RGB Pro hardware, what is only implemented
from the vendor software, and what is not supported. It also explains how to verify a feature on new
hardware. The status labels match the feature statuses in the model description in the code
(`crates/tuxmouse-hal/src/drivers/m811/info.rs`), and the app and `tuxmousectl info` show the same labels.

The detailed evidence is in [`re/HARDWARE_VERIFICATION.md`](re/HARDWARE_VERIFICATION.md), and the protocol
is described in [`PROTOCOL.md`](PROTOCOL.md).

## Status labels

| Label | Meaning |
|---|---|
| **Hardware verified** | Tested on a real M811, and the effect or the read-back was observed. |
| **Implemented** | The wire format comes from the vendor software. It has not been fully tested on hardware. |
| **Experimental** | Partly understood. It may not behave exactly like the vendor software. Off unless enabled. |
| **Unsupported** | Not available on this model, or the firmware does nothing with it. |

## Tested device

| Item | Value |
|---|---|
| Model | Redragon M811 RGB Pro |
| Connection tested | 2.4 GHz wireless dongle, `258a:002f` |
| Firmware id | `2911` |
| Sensor | PAW3395 (code `0x17`) |
| Wired connection `258a:002e` | Supported in code; not hardware tested |

## Feature matrix

Feature rows use the `ModelInfo` statuses. The sub-rows give the evidence behind them.

| Feature | Status | Evidence |
|---|---|---|
| Read configuration | Hardware verified | General block and button matrix read and decoded on the dongle |
| Battery level and charging state | Hardware verified | Read on hardware |
| Link (online) status | Hardware verified | Read on hardware |
| DPI stages and DPI stage colours | Hardware verified | Stage 1 changed 1000 → 400 → 1000 DPI and the cursor speed changed. The wheel LED follows the active stage colour |
| Polling rate | Hardware verified | Report interval measured at 125 Hz, 1000 Hz and back to 125 Hz. The 250 Hz and 500 Hz codes are from the vendor configuration and are not yet measured |
| Button mapping | Hardware verified | Keyboard keys (side key remapped to a digit and restored); mouse buttons (middle click); DPI+ through the GUI; media keys on the keyboard path (Volume down, see below) |
| Lighting | Hardware verified | Mode switch of Off, Colorful Streaming, Steady, Breathing, Neon and Flicker set and checked on hardware (the parameters are listed below) |
| Factory reset | Implemented | Not tested on hardware |
| Profile import and export | Implemented | Host-side file format; not tested on hardware |
| Onboard macros | Experimental | Layout is not hardware-verified. Read back before writing |
| Per-application profiles | Experimental | Rules are saved, but automatic switching is not implemented yet (the app says so) |

### Lighting effects

| Effect | Status | Notes |
|---|---|---|
| Off | Hardware verified | Mode byte set and checked on hardware |
| Colorful Streaming | Implemented | Mode switch renders on hardware. Speed and brightness not individually tested |
| Steady (7 preset colours) | Implemented | Preset indices 0, 1, 5 and 7 verified (7 is magenta). Indices 2, 3, 4 and 6 are not tested (see below) |
| Breathing | Implemented | Mode switch renders on hardware. Speed and colour list not individually tested |
| Neon | Implemented | Mode switch renders on hardware. Speed not individually tested |
| Flicker | Implemented | Mode switch renders on hardware. Colours not individually tested |
| Colorful Steady | Not offered in the app | Renders a single-colour gradient on hardware. `tuxmousectl` refuses it, even with `--experimental` |
| Colorful Tail, Stars Twinkle, Wave | Unsupported | The firmware lights nothing for these modes |

The Steady effect's brightness nibble was observed only at 4. Other brightness values are not tested.

## Known limits

* Steady offers seven preset colours only. Magenta is written as preset index 7, the value observed on
  hardware. Index 6 is untested and never written (see [PROTOCOL.md](PROTOCOL.md#63-steady-colour-palette)).
  Blue, yellow and cyan are untested.
* Media keys: keys sent as keyboard usages work on Linux. Volume down has been verified on hardware. Other
  keyboard-path usages follow the usage table and are not each tested. Media player, Email, My computer and
  Web favorites are sent as a consumer-control bitmap that Linux ignores, so they work on Windows only.
* A button holding a vendor media code (`22 ..`) is shown as *Vendor media code* and does nothing on Linux.
  Choose the media key again to rewrite it.
* Web search sends the usage that Linux maps to Find, and Web home the one it maps to WWW.
* Colorful Steady is not offered in the app. Colorful Tail, Stars Twinkle and Wave are unsupported.
* The Flicker colour storage format is not understood (see
  [PROTOCOL.md](PROTOCOL.md#64-open-questions-for-lighting)).
* Factory reset and macros have not been run on hardware.

## Verifying on new hardware

Verification is only useful when it is repeatable and reversible. Follow these steps.

1. **Identify the device.** Run `tuxmousectl list` and `tuxmousectl info`. Record the USB ID, the firmware
   id, and the connection. Use `tuxmousectl descriptor /dev/hidrawN` to record the report table.
2. **Capture read-only fixtures.** Run `tuxmousectl probe /dev/hidrawN --macros --save DIR`. This reads the
   identity, online state, battery, the general block, the button matrix and the macro slots, and stores the
   raw replies. If you are contributing them, add them to `crates/tuxmouse-hal/tests/fixtures/` (see
   [DEVELOPMENT.md](DEVELOPMENT.md#golden-fixtures)).
3. **Back up.** Run `tuxmousectl export backup.json` before any write. Keep the file until testing is done.
4. **Test one feature at a time.** Change one setting, then read it back with `tuxmousectl dump`. Check the
   effect with your own eyes or with a measurement. Return the setting to the value in the backup.
5. **Check unknown bytes.** `dump` prints decoded values only, so it hides raw bytes. After every write,
   capture the raw replies again with `tuxmousectl probe /dev/hidrawN --save DIR2`, then compare the two
   captures with `diff`. Only the bytes you intended should differ. The marker at general byte `0x90` is
   expected to change.
6. **Restore.** Run `tuxmousectl import backup.json` at the end, then capture and diff again to confirm the
   configuration matches the original.
7. **Report the result.** State the device, firmware id, connection, the feature, the steps and the observed
   result. Append the evidence to [HARDWARE_VERIFICATION.md](re/HARDWARE_VERIFICATION.md), then update the
   matrix above and [PROTOCOL.md](PROTOCOL.md) to match.

Do not send commands that are not in [PROTOCOL.md](PROTOCOL.md) to test a device. Do not test factory reset
unless you accept losing the configuration.
