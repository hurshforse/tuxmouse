# Hardware verification log — Redragon M811 RGB Pro, 2.4 GHz dongle (258a:002f)

Date: 2026-12-20. Firmware id (PSD, cmd 0x01): `2911`. Sensor code 0x17 (PAW3395).
All tests used `tuxmousectl` (driver path, read-modify-write + read-back verification)
except the Steady colour-index probes, which used a guarded one-off script that changed
only byte 0x40 bits 0-3. Every change was reverted; final state equals the original dump
except general block byte 0x90 (`03` → `A5`, the marker the vendor app always writes).
After any write, 0x90 reads back as written (`A5`); the `03` was the factory value.

| Feature | Test | Observation | Status |
|---|---|---|---|
| Polling rate | B[2] low nibble 1→4→1 | measured report interval 9.0 ms → 1.0 ms → 9.0 ms (125/1000/125 Hz) | **Hardware verified** |
| DPI stages | stage 1 1000→400→1000 (code = dpi/50−1) | cursor visibly ~40 % speed | **Hardware verified** |
| DPI stage colours | user pressed DPI+ repeatedly | **the wheel LED is the DPI-stage indicator**: stage 1 red, 2 blue, then magenta, orange (= stored stage colours) | **Hardware verified** |
| Button remap (keyboard) | side key 8: `21 00 25 00` ('8') ↔ others | remap takes effect immediately; restore works | **Hardware verified** |
| Media key, vendor encoding | side key 8 = `22 80 00 00` (Vol−) | key stops typing '8'; the mouse SENDS input report `02 80 00 00`, but Linux ignores it: the descriptor declares report 2's bits as Input(Constant) (`95 08 81 03`), so hid-input drops them. **Does not work on Linux.** | Vendor encoding unusable on Linux |
| Media key, keyboard-path encoding | side key 8 = `21 00 EE 00` (keyboard usage 0xEE) | volume goes down (Linux hid_keyboard[0xEE] = KEY_VOLUMEDOWN) | **Hardware verified** |
| LED mode byte 0x3d | each value set via the driver | 0 = off ✔, 1 = Colorful Streaming ✔, 2 = Steady ✔, 3 = Breathing (pulses) ✔, 4 = nothing lit ✘, 5 = whole-mouse hue shift (Neon) ✔, 6 = static single-colour gradient, bright front → dark rear (not "multi-colour"); user later confirmed "Colorful Steady" does not work → removed ✘, 7 = flashing/blinking (Flicker) ✔, 8 = nothing lit ✘, 9 = nothing lit ✘ | see column |
| Steady colour | byte 0x40 low nibble | it is a **preset index**, not RGB: 0 red, 1 green, 5 orange, 7 magenta (6 untested). Bytes 0x41..0x43 are ignored by the firmware. High nibble = brightness (4). | **Hardware verified** |
| Notify report 7 | passive capture while pressing DPI± | no report-7 traffic observed | not observed |
| Macros | — | not tested (user declined) | Experimental |
| Factory reset (0x40) | — | not tested | Implemented |

Linux keyboard-usage → evdev mapping relied on (drivers/hid/hid-input.c `hid_keyboard[]`):
0x7F Mute, 0x80 VolumeUp, 0x81 VolumeDown; 0xE8 PlayPause, 0xE9 StopCD, 0xEA PreviousSong,
0xEB NextSong, 0xEC EjectCD, 0xED VolumeUp, 0xEE VolumeDown, 0xEF Mute, 0xF0 WWW,
0xF1 Back, 0xF2 Forward, 0xF3 Stop, 0xF4 Find, 0xF5 ScrollUp, 0xF6 ScrollDown, 0xF7 Edit,
0xF8 Sleep, 0xF9 Coffee/ScreenLock, 0xFA Refresh, 0xFB Calc.
Windows does not map 0xE8–0xFB, so a mouse configured this way and later used on Windows
will not have working media buttons (0x7F–0x81 may work there).
