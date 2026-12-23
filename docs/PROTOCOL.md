# Redragon M811 RGB Pro: configuration protocol

This is the working specification of the USB HID configuration protocol that TuxMouse
speaks to the Redragon M811 RGB Pro. It merges the static reverse-engineering notes in
[`re/PROTOCOL_FINDINGS.md`](re/PROTOCOL_FINDINGS.md) with the real-hardware results in
[`re/HARDWARE_VERIFICATION.md`](re/HARDWARE_VERIFICATION.md). Where the two disagree,
**the hardware result wins**.

The raw evidence (vendor-binary analysis, emulation notes, the vendor text tables) stays in
[`docs/re/`](re/). Read it when you need the reasoning behind a row.

## Evidence tags

Every item below carries one tag:

| Tag | Meaning |
|---|---|
| **Hardware-verified** | Observed on a real M811 (dongle `258a:002f`, firmware id `2911`) with read-back or a measured effect. |
| **Code-confirmed** | Read from the vendor binary's disassembly or tables, and implemented in TuxMouse, but not tested on hardware. |
| **Inferred** | Deduced from structure or strings. Not run on hardware. |
| **Unknown** | Not resolved. TuxMouse preserves these bytes or refuses to send them. |

Only the dongle (`002f`) has been exercised on hardware. Wired (`002e`) behaviour is
Code-confirmed.

## Device identity

| Item | Value | Tag |
|---|---|---|
| Vendor ID | `258a` (SinoWealth) | Hardware-verified |
| Wired product ID | `002e` | Code-confirmed (wired not tested) |
| 2.4 GHz dongle product ID | `002f` | Hardware-verified |
| Firmware id (PSD) | `2911` (`32 39 31 31`) | Hardware-verified |
| Sensor | PAW3395 (sensor code `0x17`, general block byte 1) | Hardware-verified |

Both product IDs expose a vendor interface (usage page `0xFF00`, usage `1`) as a hidraw
node. The node with an 8-byte feature report is the command channel, the node with a
520-byte feature report is the data channel, and the 8-byte input report is notify. On
Linux these three report IDs share one hidraw node, so TuxMouse uses report IDs 5, 8 and 7
on that node. (Code-confirmed from the vendor's enumeration logic; the hardware test
used this layout successfully.)

## 1. Transport

### 1.1 Command frames (report 5)

Sent with `SetFeature`, 8 bytes:

```text
05 <op> <p1> <p2> <p3> <p4> 00 00
```

Read back with `GetFeature(report 5)`. The reply has the same report ID in byte 0 and
the answer in bytes 2..5. Byte 1 echoes the opcode. Hardware-verified.

### 1.2 Data frames (report 8)

Writes use `SetFeature(report 8)`, 520 bytes:

```text
08 <op> <len_hi> <len_lo> 00 00 00 00 <512-byte data area, zero padded>
```

`len` is big-endian and equals the payload length: `0x0092` for the general block,
`0x0050` for the button matrix, `0x0200` for a macro slot.

Reads use `GetFeature(report 8)`, 520 bytes. The reply has the header `08 <op> 00 00 00
00 00 00`, and the data starts at byte 8. Hardware-verified (for `op` 0x21 and 0x22).

There is no checksum. The only integrity markers are the `0x64` head byte, the `0xA5` tail
marker at general offset 0x90, and `0xA5` at matrix offset 80 (see sections 4 and 5).

### 1.3 Timing and retries (Code-confirmed; TuxMouse `Timing::REAL`)

| Step | Delay |
|---|---|
| `SetFeature` command → `GetFeature` reply | 20 ms |
| After a write, before the next read | 100 ms |
| After a factory reset | 500 ms |
| Retry of a failed `SetFeature` or `GetFeature` | up to 3 attempts (2 retries), 200 ms apart |

### 1.4 Notify (input report 7)

The driver may read 8-byte input reports `07 <type> ...`. Event types are listed in
section 8. **Code-confirmed; not observed on hardware.** TuxMouse logs them and does not act
on them.

## 2. Opcode table

Command opcodes sent on report 5. Only the opcodes below are ever sent. The allowlist is
`cmd_allowed` in `crates/tuxmouse-hal/src/drivers/m811/mod.rs`, and `tuxmousectl probe`
has its own read-only subset.

| Op | p1..p4 | Reply / data | Purpose | Safety class | Tag |
|---|---|---|---|---|---|
| `0x01` | 0 | report 5, bytes 2..5 = `32 39 31 31` | Identify (firmware id) | Read | Hardware-verified |
| `0x80` | 0 | report 5, bytes 2,3 = `01 01` when online | Link / online state | Read | Hardware-verified |
| `0x90` | 0 | report 5, byte 2 = `11` (not charging) or `10` (charging), byte 3 = percent | Battery | Read | Hardware-verified (`11`); `10` Code-confirmed |
| `0x21` | 0 | report 8 general block (146 bytes) | Read general block, dongle | Read | Hardware-verified |
| `0x11` | 0 | report 8 general block | Read general block, wired | Read | Code-confirmed |
| `0x22` | 0 | report 8 button matrix (80 bytes) | Read button matrix, dongle | Read | Hardware-verified |
| `0x12` | 0 | report 8 button matrix | Read button matrix, wired | Read | Code-confirmed |
| `0x31` | slot 1..20 | report 8 macro slot | Read onboard macro | Read | Code-confirmed (experimental) |
| `0x40` | p1 = `01` only | none | Factory reset | **Destructive**, gated | Code-confirmed (not tested on hardware) |

Data writes (report 8, `SetFeature`):

| Op | Length | Payload | Tag |
|---|---|---|---|
| `0x21` (dongle) / `0x11` (wired) | `0x0092` | 146-byte general block, read first | Hardware-verified (dongle) |
| `0x22` (dongle) / `0x12` (wired) | `0x0050` | 20 × 4-byte codes (16 used). Dongle only: an 81st byte `A5` at offset 80, beyond the `len` field. The wired payload is 80 bytes with no marker | Hardware-verified (dongle) |
| `0x30` | `0x0200` | macro slot (section 9): 511-byte record (1 index byte plus a 510-byte zero-padded stream) | Code-confirmed (experimental) |

The connection mode selects the operation pair: wired uses `0x11`/`0x12`, the dongle uses
`0x21`/`0x22`. The vendor table also lists `0x31` as a general-block read for an unused
third mode; TuxMouse never sends it. On `0x31` it only reads macro slots.

## 3. Operations and their order

Config writes are read-modify-write. TuxMouse does the following on each apply:

1. Identity check (`0x01`).
2. Read the general block (`0x21` or `0x11`) and the button matrix (`0x22` or `0x12`).
3. Check both are sane. For the general block: sensor code `0x17`, polling code 1..4, a DPI
   stage byte with 1..8 enabled stages and a current stage within that count, and every DPI
   code at most 519.
4. Patch only the fields that changed. Preserve every other byte verbatim.
5. Write the general block (`len 0x0092`) with the `0x64` head marker and the `0xA5` tail
   marker at 0x90 (Hardware-verified: the device reads 0x90 back as the value written, so the
   marker is applied on every write), then read it back and compare.
6. Write changed macros, if any (experimental), reading each back.
7. Write the button matrix with only the changed buttons patched, then read it back and compare.

A block that did not change is not written. The read-back is the verification
(`Applied and verified` in the CLI).

## 4. General block (146 bytes, data offset 0)

| Off | Meaning | Tag |
|---|---|---|
| 0 | Head marker, always `0x64` in the vendor's writes and in dumps | Hardware-verified (dumps show `64`) |
| 1 | Low 6 bits = sensor code (`0x17` = PAW3395). Upper 2 bits preserved | Hardware-verified |
| 2 | Low nibble = polling code: `1` = 125 Hz, `2` = 250 Hz, `3` = 500 Hz, `4` = 1000 Hz. Bit 7 = XY-independent DPI flag | Codes 1 and 4 Hardware-verified; 2 and 3 Code-confirmed. Bit 7 Inferred |
| 3 | High nibble = 1-based current DPI stage among enabled stages. Low nibble = number of enabled stages | Hardware-verified (`15` = stage 1 of 5) |
| 5..20 | X DPI table: up to 8 × `u16` little-endian | Hardware-verified (encoding below) |
| 21..36 | Y DPI table, used only when XY-independent | Code-confirmed |
| 37..60 | Stage colours, 3 bytes RGB each, enabled stages packed in order | Code-confirmed; wheel colour observed on hardware |
| 61 (`0x3d`) | LED mode byte (section 6) | Hardware-verified for listed values |
| `0x3e`..`0x85` | Per-effect parameter slots (section 6) | See section 6 |
| `0x86`..`0x8f` | Unknown | Unknown (preserve) |
| `0x90` | Tail marker, host writes `0xA5` | Hardware-verified (see note) |
| `0x91` | Unknown | Unknown (preserve) |

**DPI encoding.** `code = dpi / 50 − 1`, `dpi = (code + 1) × 50`. Example: `1000` DPI is code
`19` (`0x13`). The valid range is 50..26000 in steps of 50 (codes 0..519). Hardware-verified.
(An earlier static claim of `/100` was wrong.)

**Tail marker note.** The factory value of byte `0x90` is `03`. After a TuxMouse write the
device reads back `A5` (the value last written). The static notes say the device "reads back
0x03"; that is superseded by the hardware log.

## 5. Button matrix (80 bytes, 16 used)

The matrix holds 20 four-byte codes. TuxMouse reads and writes 16 positions:

| Pos | Button | Factory default (hardware) |
|---|---|---|
| 1 | Left | `11 01 00 00` |
| 2 | Right | `11 02 00 00` |
| 3 | Wheel click | `11 04 00 00` |
| 4 | Back | `11 08 00 00` |
| 5 | Forward | `11 10 00 00` |
| 6 | DPI + | `41 01 00 00` |
| 7 | DPI − | `41 02 00 00` |
| 8 | Mode switch, underside (slot 7 zero-based) | `50 06 00 00` (read, kept, never changed by TuxMouse) |
| 9..16 | Side keys 1..8 | `21 00 1e 00` … `21 00 25 00` (keys 1..8) |

Position 8 is not a button. It is the underside **Off / On / Eco** power switch. The firmware
reports the code `50 06` there (the vendor's "Switch mode"). TuxMouse keeps whatever code the device
reports for this position, on every write, and does not offer it in the app or the CLI. The position
keeps its number, so the other buttons keep theirs. Profiles from before this change still load.

### 5.1 Code table

| Type byte | Bytes 1..3 | Meaning | Tag |
|---|---|---|---|
| `11` | mask: `01` L, `02` R, `04` M, `08` back, `10` forward; then `00 00` | Mouse button | Hardware-verified (defaults) |
| `12` | `01` = wheel up, `FF` = wheel down; `00 00` | Wheel | Code-confirmed |
| `21` | modifiers, key1, key2 | Keyboard combination. Modifier bits: `01` LCtrl, `02` LShift, `04` LAlt, `08` LGui, `10` RCtrl, `20` RShift, `40` RAlt, `80` RGui | Hardware-verified (`21 00 25 00` = '8') |
| `21` | `00`, usage, `00` | **Media key via keyboard path** (Linux-working). See 5.2 | Usage `EE` Hardware-verified; others Code-confirmed |
| `22` | consumer bitmap, 3 bytes | **Vendor consumer bitmap**. Windows-only (see 5.2) | Hardware-verified that it does not work on Linux |
| `31` | mask (`01` L, `02` R, `04` M), interval ms, count | Repeat click (double click = `31 01 32 02`) | Code-confirmed |
| `32` | HID usage, interval ms, count | Fire key | Code-confirmed |
| `41` | `00` cycle, `01` DPI +, `02` DPI − | DPI keys | `01`, `02` Hardware-verified (defaults); `00` Code-confirmed |
| `42` | DPI code (`dpi/50 − 1`) | DPI lock (snipe). TuxMouse refuses values above 12800 DPI | Code-confirmed |
| `50` | sub-function | Special functions (below) | See 5.3 |
| `70` | macro slot 1..20, mode, count | Macro (mode `01` cycle N times, `02` while held, `04` until any press) | Code-confirmed (experimental) |

Codes TuxMouse does not decode (`Raw`) are preserved on the wire only if they were read from
the device. A raw code with an unknown type byte is refused.

### 5.2 Media keys

Linux only receives media keys that the mouse sends as **keyboard usages** (`21 00 <usage> 00`).
The consumer bitmap (`22 ...`) is ignored by Linux's HID driver because the firmware declares
those bits as constant in the report descriptor.

| Key | Keyboard-path usage (`21 00 <u> 00`) | Linux works | Tag |
|---|---|---|---|
| Play/Pause | `E8` | Yes | Code-confirmed |
| Stop | `E9` | Yes | Code-confirmed |
| Previous | `EA` | Yes | Code-confirmed |
| Next | `EB` | Yes | Code-confirmed |
| Volume up | `ED` | Yes | Code-confirmed |
| **Volume down** | **`EE`** | **Yes** | **Hardware-verified** |
| Mute | `EF` | Yes | Code-confirmed |
| WWW home / back / forward / stop / search / refresh | `F0` / `F1` / `F2` / `F3` / `F4` / `FA` | Yes | Code-confirmed |
| Calculator | `FB` | Yes | Code-confirmed |
| Media player, Email, My computer, Web favorites | none (vendor bitmap only) | **No, Windows only** | Hardware-verified (bitmap encoding does not work on Linux) |

Linux maps usages `E8..FB` through `hid_keyboard[]` in the kernel's `hid-input.c`. The
decoder also accepts legacy usages `7F` (mute), `80` (volume up) and `81` (volume down).

The consumer bitmap (`22 b1 b2 b3`) for the keys above is still encoded and decoded by
TuxMouse (e.g. Volume down = `22 80 00 00`). It types nothing on Linux and is Windows-only.
For keys that also have a keyboard-path usage, a stored `22 ..` code (as the vendor app
writes it) decodes as a raw vendor code rather than the media key, so choosing the media key
for that button is a real change and rewrites it as `21 00 <usage> 00`. Bitmap-only keys
(Media player, Email, My computer, Web favorites) decode as media keys.

Web search sends usage `F4` (Linux "Find") and Web home sends `F0` (Linux "WWW"): these are the
closest usages the kernel maps, so the events are not exactly the labels' names. A plain key
binding with no modifiers on one of these usages is stored as the media key, because the mouse
reads it back that way.

### 5.3 Special `50` sub-functions

| Bytes | Meaning | Tag |
|---|---|---|
| `50 02` | RGB on/off (lighting toggle) | Code-confirmed |
| `50 04` | Polling rate switch | Code-confirmed (vendor table) |
| `50 07` | RGB switch (lighting effect cycle) | Code-confirmed (vendor table) |
| `50 06` | "Switch mode", the factory code of the underside Off / On / Eco switch (position 8). Kept as raw and never changed by TuxMouse | Hardware-verified as default; Eco turns the lights off (2026-12-22) |
| `50 00` / `50 01` | Disable. The vendor reader uses `00`, its writer uses `01` | Unknown which the firmware prefers. TuxMouse writes `01` |
| `50 03`, `50 05`, `50 08`, `50 09`.. | Unknown | Unknown. TuxMouse does not write them |

Only write `50 xx` values that were read from the device. TuxMouse refuses to write an
unobserved raw code such as `raw:50:08`.

## 6. Lighting

### 6.1 Effect (mode byte `0x3d`)

Mode byte values, observed on hardware by setting each one with the driver:

| Byte | Effect (TuxMouse name) | Hardware result | TuxMouse status |
|---|---|---|---|
| `00` | Off | Dark | Hardware-verified |
| `01` | Colorful Streaming | Works. Ignores the colour lists | Hardware-verified |
| `02` | Steady | Solid colour from the RGB list at `0x5e` (section 6.3) | Hardware-verified |
| `03` | Breathing | Pulses. One custom colour verified | Hardware-verified |
| `04` | Vendor list name "Colorful Tail" | Draws nothing | Unsupported, refused |
| `05` | Neon (whole-mouse hue shift) | Works | Hardware-verified |
| `06` | Vendor list name "Colorful Steady" | Draws nothing. Keys keep the colour of the previous Steady setting | Unsupported, refused |
| `07` | Flicker | Blinks | Hardware-verified |
| `08` | Vendor list name "Stars Twinkle" | Draws nothing | Unsupported, refused |
| `09` | Vendor list name "Wave" | Draws nothing, all lights dark | Unsupported, refused |
| `0a` | Unknown | Not observed. It ran in a timed pass the owner missed | Unknown |

TuxMouse refuses to write `04`, `06`, `08` and `09` (`lighting_mode_allowed`). The decoder still
reads them as their effect names, so the GUI and CLI can show a device that reports one. Old
profiles that hold these effects still load.

### 6.1a Power switch and Eco

The underside switch has three positions: Off, On and Eco.

* **Eco turns every light off**, whatever the lighting configuration. Hardware-verified on
  2026-12-22. TuxMouse cannot detect Eco. Detection has not been investigated.
* Lighting settings survive power off. The lights come back with the same effect after the
  switch goes Off and then On (not Eco). Hardware-verified with Steady, 2026-12-22.
* Settings are kept in the mouse's permanent memory. Each write may wear it, and the endurance is
  unknown. The app writes the general block only when you apply an edit. Avoid any automatic or
  repeated lighting writes, such as a timer or a polling loop.

### 6.2 Parameter slots

Speed and brightness are nibbles in the range 0..4. Both are Code-confirmed unless noted.

| Effect | Offset(s) | Layout | Tag |
|---|---|---|---|
| Colorful Streaming | `0x3e` | high nibble = brightness, low nibble = speed | Code-confirmed |
| | `0x3f` | direction flag (`01` = reversed) | Code-confirmed |
| Steady | `0x40` | high nibble = brightness, **low nibble = entry in the colour list** at `0x5e` (section 6.3) | Hardware-verified (brightness 4 and 1; the colour from list entry 0) |
| | `0x41`..`0x43` | Ignored by the firmware for Steady. TuxMouse does not write them | Hardware-verified (ignored) |
| Breathing | `0x44` | high nibble = brightness, low nibble = speed | Code-confirmed |
| | `0x45` | colour count (1..7) | Code-confirmed; count 1 hardware-verified |
| | `0x46`.. | RGB list, 3 bytes each | Hardware-verified for one custom colour (`5a00ff`, violet). Several colours not tested |
| Neon | `0x5c` | low nibble = speed | Code-confirmed |
| Steady colour list | `0x5e`..`0x72` | Seven RGB entries, 3 bytes each. Steady reads entry `min(index, 6)`. Entry 0 holds the colour TuxMouse writes | Entry 0 Hardware-verified; the rest Inferred (section 6.3) |
| Mode 6 (vendor "Colorful Steady") | none | Mode 6 draws nothing, even with ten colours at `0x5e` (tested). TuxMouse does not write mode 6 | Hardware-verified (draws nothing) |
| Flicker | `0x7d`..`0x82` | two RGB colours (device default `02 03 04 / 05 06 07`) | Unknown. See 6.4 |

The effect-specific offsets for Colorful Tail, Stars Twinkle and Wave (`0x5b`, `0x83`, `0x84`)
are not exposed by TuxMouse.

### 6.3 Steady colour

Steady draws **one RGB colour**, taken from a list of RGB entries at `0x5e`. The low nibble of
byte `0x40` selects the entry. The high nibble is the brightness. Bytes `0x41`..`0x43` are
ignored by the firmware, and TuxMouse never writes them.

| Index (low nibble of `0x40`) | Colour read from | Tag |
|---|---|---|
| 0 | `0x5e`..`0x60` | Hardware-verified. Any RGB written there shows as that colour |
| 1..5 | `0x61`..`0x6f` | Inferred from the layout. Indices 1 (green) and 5 (orange) matched the 2026-12-20 readings. 2..4 untested |
| 6..15 | `0x70`..`0x72` (decoded as entry 6) | Index 7 showed magenta on 2026-12-20. Not re-tested |

The default list is red, green, blue, yellow, cyan, orange (`ff4600`) and magenta. The
2026-12-20 hardware log read this byte as a preset index. That reading is superseded.

**How TuxMouse writes Steady.**

* Brightness goes in the high nibble of `0x40`. Changing only the brightness leaves the index and
  the list alone.
* If the colour changes, TuxMouse sets index 0 and writes the RGB to `0x5e`..`0x60`. This
  overwrites list entry 0, the default red. The other list entries are not touched.
* If the colour is unchanged, the index and the list are not written. TuxMouse never selects an
  index other than 0 itself. An index the device already holds is kept as read.
* Any RGB value is accepted. Steady always has exactly one colour.

Only index 0 with a custom colour has been verified on hardware. The other entries are inferred,
and only the brightness values 4 and 1 were checked.

### 6.4 Open questions for lighting

* Flicker colours (`0x7d`..) read back as `02 03 04 / 05 06 07` on the device default. These
  look like small index values, not RGB. TuxMouse currently treats them as RGB. Unknown. Flicker
  colours are not tested on hardware.
* Mode `06` draws nothing on hardware (2026-12-22), even with colours at `0x5e`. TuxMouse refuses it.
* Breathing with several colours, Neon speed, and mode `0a` are not tested. See
  [`re/HARDWARE_VERIFICATION.md`](re/HARDWARE_VERIFICATION.md#2026-12-22-lighting-re-test).

### 6.5 Body and wheel colours

* No way to give the body lights (side keys, logo and rear strip) separate colours was found. A
  colour set for Steady or Breathing applies to all of them. Colorful Streaming draws its own
  fixed rainbow.
* The wheel shows the colour of the active DPI stage (section 7). It can differ from the body.
* libratbag's `driver-sinowealth.c` documents the same LED layout for related SinoWealth mice.
  It is a public reference only. The observations above come from this mouse.

## 7. DPI stages and polling

* Stages: up to 8 are stored (X table at `0x05`..`0x14`, Y table at `0x15`..`0x24`, colours at
  `0x25`..`0x3c`). The CLI
  help text says 1..5 stages, but the validator accepts 8 (`DpiLimits::max_stages = 8`).
  Hardware-verified for 5 stages. The 8-stage layout is Code-confirmed.
* Each stage has its own colour. The colour of the **active** stage is shown by the wheel LED
  on hardware (Hardware-verified).
* Polling: codes in section 4, byte 2.

## 8. Notify events (input report 7)

Code-confirmed from the vendor's handler; **not observed on hardware**. Byte 1 is the type.

| Type | Meaning | Tag |
|---|---|---|
| `10`, `11` | DPI stage changed; low nibble of byte 3 = new stage (1-based, enabled stages) | Code-confirmed |
| `20`, `21` | LED effect changed (RGB Switch key); byte 2 = mode byte | Code-confirmed |
| `40`, `41` | Profile / connection mode switch | Code-confirmed |
| other | Ignored by the vendor app. Battery is polled with `0x90` instead | Unknown |

The meaning of `10` vs `11` and `20` vs `21` is Unknown.

## 9. Macros (experimental)

Macros are onboard, up to **20 slots** of **up to 168 events**. The slot record is 511 bytes (index byte plus a 510-byte
zero-padded stream), sent with `len 0x0200` (one slot per `0x30` write). TuxMouse writes macros only with `--experimental` or the GUI's
experimental option. **Not Hardware-verified.** Read back and compare an existing slot before
writing anything.

Slot layout (data offset 0 = `buf[8]` of the report 8 frame):

| Offset | Meaning |
|---|---|
| 0 | Slot index, 1..20 |
| 1..2 | Event count, **big-endian** |
| 3.. | Events, 3 bytes each |
| rest | Zero padding so the stream is 510 bytes |

Event (3 bytes): `b0 = up_bit | (type << 4) | ((delay >> 8) & 0x0F)`, `b1 = delay & 0xFF`,
`b2 = code`.

| Type | Code `b2` | Meaning |
|---|---|---|
| 1 | mask `01` L, `02` R, `04` M, `08` back, `10` forward | Mouse button |
| 2, 3 | signed amount | Unknown axis, not producible from the UI |
| 4 | signed amount | Wheel (positive = up) |
| 5 | HID keyboard usage | Keyboard key |
| 6 | modifier mask `01` Ctrl, `02` Shift, `04` Alt, `08` Win | Modifier |

`up_bit` (`0x80`) marks release for types 1, 5 and 6. Delay is in milliseconds, 12 bits, and
the writer forces `b1` to at least 1. The exact stream terminator and the count semantics are
Code-confirmed only.

## 10. Safety

### Never send

* Opcode `0x40` with any `p1` other than `01`, and `0x40 01` except for a user-requested
  factory reset.
* Report 6 (`FF01`). The application never uses it.
* Opcode `0x75`. In libratbag's `driver-sinowealth.c` it is the firmware-update (DFU) command for
  related SinoWealth mice. Never send it to this mouse.
* Any opcode not listed in section 2. This includes the whole `0x5x`–`0xFx` range. A
  firmware-update or bootloader command has not been located on this mouse, and its absence is
  not proven.
* Any general-block write without a read of the same block first.
* Bytes `0x86`..`0x8f` or `0x91` of the general block, or raw matrix codes, with values that
  were not read from the device.
* A macro slot write before a hardware read-back of an existing slot confirms the layout.
* Colour indices, DPI codes or modes outside the ranges in this document. Such inputs are
  rejected, never clamped into a different command.

### Read-only probing

`tuxmousectl probe` sends only:

* `0x01`, `0x80`, `0x90` with `p1 = 0`;
* `0x11`/`0x12` on the wired PID, or `0x21`/`0x22` on the dongle PID, with `p1 = 0`;
* `0x31` with `p1` in 1..20 (only with `--macros`).

It never sets report 8 and never touches report 6.

## 11. Unknown and unresolved

* Meaning of general-block bytes `0x86`..`0x8f` and `0x91`.
* Software detection of the Eco position. Not investigated. Candidates: general block bytes
  `0x86`..`0x8f`, the upper bits of `0x00` and `0x01`, and `0x90`; replies to commands `0x80` and
  `0x90`; input report 7 while the switch is toggled.
* Meaning of `50 06` beyond the Off / On / Eco switch, and whether `50 00` or `50 01` is the
  firmware's disable code.
* Matrix codes `50 03`, `50 05`, `50 08`, `50 09`.
* Notify event subtypes `10`/`11`, `20`/`21`.
* Macro axis types 2 and 3, and the terminator semantics.
* Steady list entries 1..15 beyond index 0 (section 6.3). Index 7 showed magenta once.
* Breathing with several colours, Neon speed, Flicker colours, and mode `0a` (section 6.1, 6.4).
* Flicker colour storage (section 6.4).
* Behaviour of wired (`002e`) hardware.
* Whether any other opcodes exist beyond the set in section 2.

## References

* [`re/PROTOCOL_FINDINGS.md`](re/PROTOCOL_FINDINGS.md): static analysis, sections 0–13.
* [`re/HARDWARE_VERIFICATION.md`](re/HARDWARE_VERIFICATION.md): hardware results (override the
  static notes).
* [`ARCHITECTURE.md`](ARCHITECTURE.md): where the protocol lives in the code.
* Code: `crates/tuxmouse-hal/src/drivers/m811/` (`codec.rs`, `mod.rs`, `macros.rs`, `info.rs`)
  and `crates/tuxmouse-core/src/keys.rs` (media usages).
