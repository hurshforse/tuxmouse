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

**Superseded 2026-12-22.** The mode 6 row ("removed") and the Steady colour row above are superseded. Mode 6 draws nothing. The Steady colour is an RGB list at `0x5e`, and the low nibble of `0x40` only selects an entry. See the 2026-12-22 section below.

Linux keyboard-usage → evdev mapping relied on (drivers/hid/hid-input.c `hid_keyboard[]`):
0x7F Mute, 0x80 VolumeUp, 0x81 VolumeDown; 0xE8 PlayPause, 0xE9 StopCD, 0xEA PreviousSong,
0xEB NextSong, 0xEC EjectCD, 0xED VolumeUp, 0xEE VolumeDown, 0xEF Mute, 0xF0 WWW,
0xF1 Back, 0xF2 Forward, 0xF3 Stop, 0xF4 Find, 0xF5 ScrollUp, 0xF6 ScrollDown, 0xF7 Edit,
0xF8 Sleep, 0xF9 Coffee/ScreenLock, 0xFA Refresh, 0xFB Calc.
Windows does not map 0xE8–0xFB, so a mouse configured this way and later used on Windows
will not have working media buttons (0x7F–0x81 may work there).

## 2026-12-22: lighting re-test

Dongle `258a:002f`, firmware id `2911`, underside switch on On. Method: one write to the LED
area per step, read back raw and identical each time, owner watching the lights. The original
LED block was restored at the end. Results taken while the switch was in Eco were discarded,
except the Eco result itself.

| Test | Bytes | Observed | Status |
|---|---|---|---|
| Eco switch position | none | All lights off, whatever the configuration (mode 1, brightness 4). In On the same config showed a rainbow. | **Hardware verified** (Eco turns the lights off) |
| Mode 6, 10 colours at 0x5e, 0x5d = 0x40 or 0x00 | `3d=06` | Dark | Mode 6 draws nothing |
| Mode 6 after Steady pink | `3d=06` | Keys 1–4 bright pink, 5–6 dim, 7–8 very dim. Rest dark. | Not a gradient effect. The keys kept the last Steady colour |
| Mode 6, same bytes, after Steady blue | `3d=06` | Blue near keys 1–4. Same leftover behaviour | Mode 6 draws nothing |
| Steady, index 0, with 0x41 = white, 0x46 = blue, 0x5e = yellow | `3d=02 40=40` | Yellow | **Hardware verified**: Steady colour is the RGB at 0x5e (index 0). 0x41 and 0x46 had no effect on Steady |
| Steady, index 0, 0x5e = `ff286e` | `3d=02 40=40` | Pink | **Hardware verified**: any RGB works. Byte order is R, G, B |
| Steady brightness 1 (`40=10`) after 4 (`40=40`) | `40=10` | Clearly dim | **Hardware verified**: high nibble = brightness |
| Colorful Streaming, speed 0, 0x5e list blue/orange, 0x46 list green | `3d=01 3e=40` | Normal full rainbow | Streaming ignores these lists |
| Modes 4, 8, 9 with 5b / 83 / 84 = 42, clicking and scrolling | `3d=04`, `3d=08`, `3d=09` | No reaction. Mode 9 fully dark | Modes 4, 8, 9 draw nothing |
| Mode 10 | `3d=0a` | **Not observed.** It ran in a timed pass the owner missed | Unknown |
| Breathing, count 1, 0x46 = `5a00ff` | `3d=03 44=42 45=01` | Pulses violet only | **Hardware verified** for one custom colour. The list at 0x46 is honoured |
| Power off for 5 s, back On (not Eco), after Steady pink dim | none | Still pink | Settings persist across power off. Each write may wear the mouse's permanent memory. Endurance is unknown |
| Steady `#ff286e` set with `tuxmousectl set lighting` (2026-12-23), starting from Streaming with Steady index 2 | `3d=02 40=40 5e=ff286e` | All body lights pink. No other bytes changed | **Hardware verified** through the TuxMouse driver. Original lighting restored |

Not tested in this round:

* Which list entry Steady indices 1–7 select. The 0x5e + 3 × index layout fits indices 0, 1 and 5. It does not explain index 7 (magenta, seen on 2026-12-20).
* Breathing with several colours.
* Flicker colours.
* Neon speed.
* Mode 10.
* Software detection of Eco. It has not been investigated. Candidates are listed in
  [NEXT_STEPS.md](../NEXT_STEPS.md).

Conclusions:

* There is no per-light control. A chosen colour applies to all body lights (side keys, logo,
  rear strip). The wheel shows the colour of the active DPI stage.
* The 2026-12-20 Steady table and the mode 6 description above are superseded by this section.
