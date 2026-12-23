# OemDrv.exe (Redragon M811 RGB PRO, VID 258A PID 002E/002F) HID protocol findings

Static analysis only. Nothing was sent to any device. Addresses are VAs in OemDrv.exe (image base 0x400000).
Confidence tags: CONFIRMED = read directly from code (or emulated from the binary's own tables with Unicorn); INFERRED = deduced from structure/strings; UNKNOWN = not resolved.
Emulation harness: `re/work/emu.py`, `keyui2hw*.py`, `hw2ui.py` (the app's own UI<->hardware key converters were executed to get the tables below).

## 0. Class and function map (class `CDrvBY24G`, debug strings give names)
| Addr | Role |
|---|---|
| 0x409850 | FindHIDDevice (picks the 3 handles, checks PSD) |
| 0x409f60 | GetPsd: cmd 0x01 |
| 0x409bf0 | SendCmd: SetFeature report 5 (8 bytes) |
| 0x409cc0 | GetCmd: GetFeature report 5 (8 bytes) |
| 0x409da0 | SendData: SetFeature report 8 (520 bytes) |
| 0x409e70 | GetData: GetFeature report 8 (520 bytes) |
| 0x409530 | notify thread (ReadFile on input report 7) |
| 0x40a020 | GetProfile (general block, cmd 0x11/0x21/0x31 + GetData) |
| 0x40a140 | SetProfile (SendData with op 0x11/0x21/0x31) |
| 0x40a420 / 0x40a540 | GetMatrix / SetMatrix (button table, op 0x12/0x22/0x32) |
| 0x40a620 / 0x40a6e0 | SetMacro (op 0x30) / GetMacro (cmd 0x31 idx) |
| 0x40a200 | online/link status (cmd 0x80) |
| 0x40a330 | battery (cmd 0x90) |
| 0x40a2d0 | Reset (cmd 0x40) |
| 0x40bcb0 | Apply_24G: read-modify-write of everything |
| 0x4311a0 | SyncDevice (read-everything path) |
| 0x40a9d0 | keyinfo_to_hardware_code (UI key -> 4-byte hw code) |
| 0x442a80 | hardware code -> UI key |
| 0x442310 | Cfg_To_Profile (parse general block) |
| 0x40b6e0 / 0x40b980 | build general block: DPI/rate part and LED part |
| 0x40e5e0, 0x40e640 | DPI -> hw code, hw code -> DPI |
| 0x40e810 | sensor code (B[1]&0x3f) -> sensor id |

## 1. Enumeration / matching (CONFIRMED, 0x410140, 0x410200, 0x409850)
* SetupDiGetClassDevs(HidGuid, DIGCF_PRESENT|DIGCF_DEVICEINTERFACE=0x12), each interface path opened with CreateFileW (share R/W, OPEN_EXISTING), then HidD_GetAttributes (VID, PID, version), HidP_GetCaps (Usage, UsagePage, Input/Output/Feature report byte lengths), HidD_GetProductString (only read, no comparison found). Entries stored in a table of 0x22c-byte records at 0x5fd440.
* Candidate PIDs: Cfg `PID` (0x2E wired) then `PID2` (0x2F dongle) (stored at 0x5f021a/0x5f021c). VID is stored but the PID match is what the loop tests (`cmp ecx,[edi]` on PID). Wait: VID/PID come from Cfg.ini.
* Among entries with that PID, only top-level collections with UsagePage==0xFF00 and Usage==1 are used:
  * FeatureReportByteLength == 8   -> `hCmd`  (opened GENERIC_WRITE 0x40000000) = report 5 channel
  * FeatureReportByteLength == 0x208 (520) -> `hData` (GENERIC_WRITE) = report 8 channel
  * else if InputReportByteLength == 8 -> `hNotify` (opened 0x12019f R/W) = report 7 input, read with ReadFile
  On Linux hidraw all of these are one node (interface 1); just use report IDs 5, 8, 7.
* Mode: nProIndex ([dev+0x44]) = 1 if PID==PID (wired), 2 if PID==PID2 (dongle). This index selects the per-mode op nibble (see section 3).
* PSD check (0x409f60 + 0x409a43): send cmd {0x01,0,0,0,0}, sleep [dev+0x48], GetCmd; the 4 bytes `buf[2..5]` of the response must equal the 4 bytes of Cfg `PSD=32,39,31,31` (hex bytes 0x32 0x39 0x31 0x31 = ASCII "2911"; I assume hex parsing, parse code not verified: INFERRED). On mismatch: "Psd unmatched", handles closed. On first match the PSD is cached (0x5f0114) and later devices are compared with it.
* "More than one device" message (tc_msg36) exists; offline text tc_msg10 "mouse is now offline". Offline detection = cmd 0x80 returning not (1,1) for the dongle (below) and SendCmd/GetCmd failing.
* Each Set/GetFeature is retried 3 times, Sleep(200 ms) between (CONFIRMED). After SendCmd the app sleeps `[dev+0x48]` ms (value not resolved; use ~20-50 ms) before GetFeature.

## 2. Transport primitives (CONFIRMED)
### SendCmd (0x409bf0) - SetFeature report 5, 8 bytes
```
buf[0]=0x05 (report id)  buf[1]=opcode  buf[2..5]=p1..p4  buf[6]=0 buf[7]=0
```
### GetCmd (0x409cc0) - GetFeature report 5, 8 bytes: buf[0]=5 requested; only buf[1..5] are consumed. Response convention: buf[1]=echo/ack, buf[2..5]=payload (see per-command).
### SendData (0x409da0) - SetFeature report 8, 520 bytes
```
buf[0]=0x08
buf[1]=op            (0x11/0x21/0x31 general, 0x12/0x22/0x32 matrix, 0x30 macro)
buf[2]=len_hi buf[3]=len_lo   (big endian payload length: 0x0092 general, 0x0050 matrix, 0x0200 macro)
buf[4..7]=0
buf[8..519]=512-byte data area (zero padded)
```
(In code the 519 byte payload starts with op at payload[0] and data at payload[7].) No checksum/xor was found in the transport; the only integrity bytes are the 0xA5 markers noted below.
### GetData (0x409e70) - GetFeature report 8, buf[0]=8, 520 bytes; the app keeps buf[8..519] (512 bytes) and drops the 7-byte header.
### Read pattern for blocks: SendCmd{op,0,0,0,0} -> sleep -> GetFeature(8).
### Input report 7 (notify thread 0x409530): ReadFile 8 bytes, buf[0]=7, buf[1]=event type, buf[2..]=args. Posts window message 0x7EB to the UI with value built from bytes. For types 0x20/0x21 the args are 4-bit-packed (hi nibble of one byte | low nibble of next); otherwise plain bytes. Event meanings (DPI changed / profile / battery push) are INFERRED only; not decoded.

## 3. Commands (report 5 opcodes, CONFIRMED unless noted)
| Opcode | Params | Reply (GetCmd/GetData) | Meaning |
|---|---|---|---|
| 0x01 | 0,0,0,0 | buf[2..5] = PSD id | identify (pure read) |
| 0x11 / 0x21 / 0x31 | 0 | report 8 data: general block | read general config for mode 1 (wired) / 2 (dongle) / 3 (unused). App uses mode = nProIndex (1 or 2) |
| 0x12 / 0x22 / 0x32 | 0 | report 8 data: matrix | read button table, same mode nibble |
| 0x31 | idx,0,0,0 | report 8 data: macro idx | read macro slot (note shares opcode value with mode 3 general read; macro read passes idx in p1) |
| 0x40 | 0x01,0,0,0 | none (0x40a2d0) | "Reset" (restore defaults) - DESTRUCTIVE to settings, not firmware |
| 0x80 | 0 | buf[2]==1 && buf[3]==1 -> online, else offline | link/online status (0x40a200, used only when nProIndex==1 check path) |
| 0x90 | 0 | buf[2]==0x10 -> charging (buf[3]=percent); buf[2]==0x11 -> not charging (buf[3]=percent) | battery (0x40a330). Polled every 30 s, two reads 2 s apart, retried 3x if they differ by >=10 |
Writes via report 8 (SendData):
| op | length field | data |
|---|---|---|
| 0x11/0x21/0x31 | 0x0092 | 146-byte general block (section 4) |
| 0x12/0x22/0x32 | 0x0050 | 20 x u32 key codes = 80 bytes; for dongle (mode 2) data[80]=0xA5 is also set |
| 0x30 | 0x0200 | data[0]=macro index (1-based), data[1..510]=macro stream (510 bytes) |
Apply order (0x40bcb0): [general read -> modify -> SetProfile 0x40a140] -> sleep -> [SetMacro per macro, Sleep] -> SetMatrix -> optional Reset (flag 0x100). Messages box "1001"/"1002" if mode/PID mismatch.
Apply reads the current block first and edits it in place (preserve unknown bytes! the app writes back the 146 bytes it read, only changing known fields). The check on the read block: B[1]&0x3f must map to a known sensor (23 -> 0x3395), B[3]!=0.

## 4. General block (146 bytes, data area offset 0; CONFIRMED from writer 0x40b6e0/0x40b980 and reader 0x442310)
| Off | Meaning |
|---|---|
| 0 | written as 0x64 by the app (purpose unknown) |
| 1 | low 6 bits = sensor code (0x17 = PAW3395 0x3395); upper 2 bits unknown, preserve |
| 2 | bits0-3 = polling-rate code 1=125 Hz 2=250 3=500 4=1000 (CONFIRMED via 0x442310 table 0x125,0x250,0x500,0x1000); bit7 = XY-independent DPI flag |
| 3 | hi nibble = 1-based position of the current DPI stage among ENABLED stages; lo nibble = number of enabled stages |
| 5..20 | X DPI table: up to 8 x u16 little endian, enabled stages packed in order |
| 21..36 | Y DPI table (same format; only filled when XY-independent) |
| 37..60 | stage colours RGB (3 bytes each, enabled stages packed in order) |
| 61 (0x3d) | LED mode: 0=off, else (mode index+1) |
| 0x3e..0x85 | per-effect parameter slots (below) |
| 0x90 | host-written 0xA5 marker; device reads back 0x03 (HARDWARE-CONFIRMED) - write 0xA5 like the app, do not expect it on read. 0x86..0x91 purpose unknown: read-modify-write, preserve as read |
DPI code for 0x3395 (**HARDWARE-CONFIRMED, corrects round 1**): code = dpi/50 - 1, decode dpi = (code+1)*50 (dump: 19,39,79,159,519 = 1000,2000,4000,8000,26000... per stage; loader builds the table from Cfg DPIRANGE=50,26000,50). The old "/100" claim was wrong.
Stage data model: up to 8 stages; Cfg default 5 stages 1000/2000/4000/8000/26000 with colours.

LED slots (slot n = LED mode n; speed/brightness are nibbles mapped via the Cfg LightUI/SpeedUI tables, default identity 0..4 - table origin 0x5f029c / 0x5f02b0, INFERRED identity):
| Slot | Offset | Layout |
|---|---|---|
| 1 | 0x3e,0x3f | [0x3e]=(bri<<4)|speed ; [0x3f]=1 if direction==3 else 0 |
| 2 | 0x40,0x41-43 | [0x40] hi=bri ; RGB colour at 0x41..0x43 (superseded: the colour is in the list at 0x5e, see HARDWARE_VERIFICATION.md 2026-12-22) |
| 3 | 0x44,0x45,0x46.. | [0x44]=(bri<<4)|speed ; [0x45]=colour count ; RGB list from 0x46 (<=7) |
| 4 | 0x5b | lo nibble = speed |
| 5 | 0x5c | (bri<<4)|speed |
| 6 | 0x5d, 0x5e.. | hi nibble bri ; colours from 0x5e (<=5) |
| 7 | 0x7c, 0x7d.. | (bri<<4)|speed ; 2 colours from 0x7d |
| 8 | 0x83 | (bri<<4)|speed |
| 9 | 0x84 | (bri<<4)|speed |
| 10 | 0x85 | lo nibble speed |
Mapping slots<->text.xml modes (Cfg LedOpt1..10 columns Speed,Light,Direct,Random,ColorNum): 1 Colorful Streaming (speed,bri,dir), 2 Steady (bri,7 colours), 3 Breathing (speed,bri,7 colours), 4 Colorful Tail (speed), 5 Neon (speed), 6 Colorful Steady (5 colours), 7 Flicker (2 colours), 8 Stars twinkle (speed), 9 Wave (speed), 10 LED OFF. Cfg OFFIndex=8 / LedMask=0xFF8 select a filtered list; the exact mapping between filtered index and slot number is UNKNOWN (loader 0x43f... not fully read). Use the effect byte [0x3d] semantics above and verify on hardware by reading back.
Brightness/speed ranges: speed 3..255 string in text.xml is for another model; here 5 levels (0..4).
Not found in the block: debounce, lift-off distance, angle snapping, motion sync (no code touching them). DR=0x125 in Cfg is just the default polling rate (125 Hz style BCD), DR_2=0x1000 (1000 Hz).

## 5. Button matrix (80 bytes = 20 x 4-byte codes; app reads/writes 16 positions, CONFIRMED by emulating 0x40a9d0 and 0x442a80)
Position order: hw index i = UI position i+1 (UI Cfg K9..K16 are positions 1..8 mouse/main buttons, K1..K8 side keys 9..16; default tuples in Cfg `Kn_1` are UI tuples `class,code,0,position`, not hardware codes).
Hardware code bytes b0..b3:
| b0 | b1 | b2 | b3 | Meaning |
|---|---|---|---|---|
| 0x11 | mask 01=left 02=right 04=middle 08=back(X1) 10=forward(X2) | 0 | 0 | mouse button |
| 0x12 | 01=wheel up, FF=wheel down | 0 | 0 | wheel |
| 0x21 | modifier byte (HID bits: LCtrl1 LShift2 LAlt4 LGui8 RCtrl10 RShift20 RAlt40 RGui80) | HID usage key1 | HID usage key2 | key combination |
| 0x22 | bitmap | bitmap | bitmap | single "keypad" bitmap key. b1: 01 Left,02 Home,04 End,08 PgDn,10 Down,40 Up,80 Right ; b2: 01 PgUp,02 '2',10 '0',20 '1' ; b3: 01..40 = '3'..'9' |
| 0x31 | mouse button mask (1 L,2 R,4 M) | interval (0x32 default) | repeat count | repeat-click: double click = {31 01 32 02}, three click = {31 01 32 03}; also fire key (UI 0x80000a4) |
| 0x32 | HID usage | interval | count | single key / fire key on a key |
| 0x41 | 00=DPI loop, 01=DPI+, 02=DPI- | | | DPI keys (UI 0x8000aa/a8/a9) |
| 0x42 | hw DPI code | | | DPI lock/snipe (UI 0x80000a6), dpi = (code+1)*50 (CONFIRMED /50) |
| 0x50 | function | | | 02=RGB on/off(UI a7), 04=UI ac, 06=UI ab (default of Cfg K16), 07=UI ae, 08=UI c2, 01/00 = disable (UI a2). Reader maps 50 00->a2 but writer emits 50 01 for a2: slight inconsistency (UNKNOWN which the firmware uses; both are treated as "disable"); names for ab/ac/ae/c2 among {report-rate switch, RGB switch, profile switch, ...} not resolved (UNKNOWN) |
| 0x70 | macro buffer id (1..20) | loop mode: 01=cycle N times, 02=until key released, 04=until any key | cycle count (>=1) | macro (UI 0x05000000) |
UI ids (from combo builder 0x413a6c..): 0x01000011 Left, 13 Right, 12 Middle, 14 Forward, 15 Back, 17 Three click, 0x080000a7 RGB on/off, a4 Fire key, 0x20000a1 Key combination, 0x80000ad custom raw code, 0x80000a2 Disable, 0x05000000 Macro, 0x04000021.. media keys (type 0x32 with consumer->VK), 0x03000030.. browser keys. Consumer/multimedia codes go through type 0x32/0x33 HID tables (VK<->HID table at 0x43dda0/0x43ddc0; full VK->HID mapping for key combos was dumped by emulation, standard HID usages).

## 6. Macros (INFERRED, 0x40b008.. builder, 0x442fa0 parser not fully read)
* 20 macro buffers max (index 1..20, "Macro number error" if total>20), written one by one with op 0x30, each 512 bytes: data[0]=index, data[1..510]=stream. Read back with cmd 0x31 idx.
* Stream: 3 bytes per event, up to 506 bytes: byte0 = (type<<4)|((delay>>8)&0xF) (bit7 set for some release events), byte1 = delay low byte (ms, min 1), byte2 = HID usage / button code; type values seen: 1 (mouse button, masks 08/10 extra), 2/3/4 (other mouse/wheel), 5 keyboard key via table 0x5a5591 VK->HID. A count (u16 BE) is stored at the head of the stream. Loop mode/count live in the key code (0x70 entry), not in the macro buffer: the reader also decodes "mode" from the first byte of the macro record (1/2/4 -> UI 0/1/2) and count from the second.
* Treat macro encoding as UNVERIFIED; do a read-back (cmd 0x31) of an existing macro before writing.

## 7. Profiles / modes
There are no user profiles on the wire (ShowProSw=0). The "profile index" is the connection mode: op nibble 1 = wired, 2 = 2.4G dongle (3 = unused, probably Bluetooth on other SKUs). Each mode has its own general block and matrix. The app profile files (macro/folders) are host-side only.

## 8. Windows-only items (not HID)
Advanced tab: double-click speed, pointer speed, scroll lines/page, pointer precision (adv_str1..5) are Windows SystemParametersInfo; skip on Linux.
Firmware: text "Firmware Update" exists but Cfg `ShowFWUpdate=0`; no code path in the sections traced that writes firmware. UNKNOWN whether other opcodes (>0x90) exist in unexplored code.

## 9. DANGEROUS / do-not-send list
* Opcode 0x40 (p1=1): Reset - wipes settings (not firmware but destructive). Only send on explicit user request.
* Never send unknown opcodes (anything not in section 3), especially 0x5x-0xFx values, since a firmware-update/bootloader entry command was not located and therefore cannot be ruled out. Do not write report 6 (FF01) at all; it is not used by this app.
* Do not write blocks without reading the current one first (unknown bytes B[0],B[1] high bits, 0x86..0x8f must be preserved).

## 10. Safe read-only probe sequence (all are GetFeature or SetFeature of a pure query)
1. HidD_GetFeature report 8/5 not before any set; real order: SendCmd {5,0x01,0,0,0,0,0,0} -> GetFeature(5): expect buf[2..5]=32 39 31 31 (PSD).
2. SendCmd 0x80 -> GetFeature(5): online state.
3. SendCmd 0x90 -> GetFeature(5): battery.
4. SendCmd {0x11} (wired) or {0x21} (dongle) -> GetFeature(8): dump 512 bytes; check B[1]&0x3f==0x17, B[2]&0xf in 1..4, B[3] != 0.
5. SendCmd {0x12}/{0x22} -> GetFeature(8): matrix, compare to default Cfg tuples.
6. SendCmd {0x31, idx} -> GetFeature(8) per macro slot (idx 1..20).
Everything else (SendData, opcode 0x40) changes device state; avoid until the reads decode sanely.

## 11. Unresolved
Name/ordering of notify events; LedMask/OFFIndex index->slot mapping; macro event type table and count header; exact meaning of block bytes 0, 0x86..0x8f; names of 0x50 sub-functions; [dev+0x48] inter-command delay; whether dongle and wired PIDs both accept op 0x11 vs 0x21 (app picks by PID).

## 12. Reconciliation with live read-only dump (258a:002f dongle) - round 2
HARDWARE-CONFIRMED:
* Report 5 replies: PSD `05 01 32 39 31 31` (ASCII hex "2911"? parsed base 16 by app), online `05 80 01 01` (bytes 2,3 == 1,1), battery `05 90 11 20` (0x11 = not charging, 0x20 = 32 %).
* Report 8 replies carry header `08 <op> 00 00 00 00 00 00` then data (e.g. `08 21 ...`, `08 22 ...`); data starts at byte 8 of the 520-byte buffer.
* General block: B[0]=0x64, B[1]=0x17 (sensor 0x3395), B[2]=0x01, B[3]=0x15 (current stage 1 of 5 enabled), X DPI u16 LE at 5.. = 0x13,0x27,0x4f,0x9f,0x207 -> dpi = (code+1)*50. LED slots 1..10 layout, slot 6 holds up to 10 colours (0x5e..0x7b, no stored count); slot 7 data 02..07 looks like firmware default.
* B[2]=1 means 125 Hz per the app's table (0x125,0x250,0x500,0x1000) and equals the app default; the dump agrees with default but a second reading at another rate would be needed to prove the mapping independently (INFERRED-STRONG).
* Matrix defaults: 11 01/02/04/08/10 (L,R,M,back,fwd), 41 01 / 41 02 (DPI+ / DPI-), 50 06, 21 00 1e / 21 00 25 etc. 0x41 and 0x11 semantics confirmed.
* DPI lock 0x42: low byte = same dpi/50-1 code (consistent with /50), not observed in dump (INFERRED).
STILL INFERRED / UNKNOWN (static analysis did not close them):
* UI ids 0xab/0xac/0xae/0xc2 and 0x50 subcodes (01/02/04/06/07/08): constants 0x80000a6 (DPI lock, hw 0x42 with code in byte1), 0x80000ab (key slot fill, copies a default 10-dword row from table 0x5fc858..), 0x80000ad (ex key table 0x5fb98c), 0x80000a4 exist, but no reliable mapping to text.xml names (reportsw/rgbsw/prosw/snipe) was derived. Treat 0x50 xx as opaque: preserve on round trip, only write values read from the device.
* LED mode byte (B[0x3d]) to text.xml effect names: modes 1..3 plausible, rest unknown; LedMask=0xFF8 may parse as 0 via GetPrivateProfileInt (ambiguity); use the dump values and the LedOpt rows rather than the mask.
* Macro stream (0x40b008..0x40b1e2): record = {idx, 510-byte stream}; 3 bytes per event as in section 6; exact type nibbles, delay encoding and terminator NOT verified, no emulation done. Do not write macros until captured from the vendor tool.
* Notify report 7 event types (0x409530, WM 0x7EB): not decoded; treat input reports as opaque/log-only.
* Bytes 0x86..0x91 of the general block: unknown, preserve.
* No firmware-update/bootloader command found, but absence cannot be proved. Never send unknown opcodes, 0x40 (reset) or report 6.

## 13. Addendum (focused RE pass 2)
Method: static disassembly (radare2) plus unicorn emulation of the vendor routines on synthetic structures (scripts in scratchpad `re/work2/m1.py..m6.py`). Tags: [CODE] = confirmed from disassembly/emulation, [INFER] = reasoned from code but not run on hardware, [UNK] = not resolved. Addresses are OemDrv.exe VAs. No device was touched. Section 5 and 6 above are superseded where they conflict with the tables below.

### 13.1 Macro stream (op 0x30 write, cmd 0x31 read) [CODE]
Writer `StMacro_To_HdMacro` = 0x40afd0 (arg1 = host macro struct, arg2 = out buffer; returns byte length). Reader `HwMacro_To_StMacro` = 0x442fa0. SetMacro = 0x40a620, GetMacro = 0x40a6e0, Apply loop 0x40c0c9..0x40c157 (calls SetMacro for macro buffers 1..n, each with 510-byte stream, 10+delay ms Sleep between, then matrix).

Wire layout of one macro slot (op 0x30 payload, length field 0x0200; data area offset 0 = payload[7]):
| data off | meaning |
|---|---|
| 0 | macro buffer index, 1..20 (1-based; SetMacro rejects idx < 1; matrix 0x70 byte1 and SyncDevice require 1..20, "Wrong Macro ID" otherwise) |
| 1..2 | event count, u16 BIG endian (writer: count = number of events written, max 168 = 0xA8) |
| 3.. | events, 3 bytes each, packed back to back, max 168 events (stream length 2+3*168 = 506 = 0x1FA bytes, global limit table: [0x6017b0]=0x1fa, [0x6017c0]=0xa8, [0x6017b4]=0x14 macros, [0x6017bc]=0xfff max delay) |
| rest | zero padding up to data[510]; SetMacro always sends 510 stream bytes (data[1..510]) after zeroing the 1021-byte buffer. Terminator = first event byte0 == 0 (reader stops there); reader errors "actions unmatch" if parsed events != count. |
Read (GetMacro): SendCmd {0x31, idx, 0, 0, 0} -> GetData; the app copies 511 bytes starting at data[1] (so data[0]=idx is dropped), i.e. same layout. Reader accepts up to 170 events.

Event (3 bytes): `b0 = (bit7 up) | (type << 4) | (delay >> 8 & 0xF)`, `b1 = delay & 0xFF`, `b2 = code`.
* delay = 12-bit milliseconds. Exact encoder rule (0x40b14b..0x40b189): nibble = (delay>>8)&0xF taken from the raw host delay (truncated to 12 bits, NO clamp in the writer); `b1 = delay & 0xFF`, but b1 is forced to 1 whenever it would be 0 (host delay 0 -> b1=1; 256 -> nibble 1, b1=1 i.e. decodes as 257; 512 -> 513). b1 is therefore never 0x00. The UI clamps to [MinUIDelay (Cfg, default 1), 4095] before it gets there (0x41b540). Delay unit: ms ("%d ms" in UI). Delay is stored IN the event it belongs to; in the host list the delay item comes AFTER its key item (list builder 0x41d6e0: key item, then delay item), so the delay is the wait that follows that event [INFER for firmware semantics; verify on hardware: send 2 events with different delays and time the output].
* bit7 (0x80) = release/up. Set only for types 1, 5, 6 when host "down" flag = 0. Types 2/3/4 never set it.
* type values (b0>>4 & 7):
| type | code byte b2 | notes |
|---|---|---|
| 5 | HID keyboard usage (table below) | normal key; VK->HID via table 0x5a5590; unknown VK -> b2=0 + debug "get wrong hid" |
| 6 | modifier mask: 01=Ctrl 02=Shift 04=Alt 08=Win | one bit per event; LEFT/RIGHT NOT distinguished (VK 0x10,0xA0,0xA1 -> 02; 0x11,0xA2,0xA3 -> 01; 0x12,0xA4,0xA5 -> 04; 0x5B,0x5C -> 08). Reader returns the LEFT variants (A2,A0,A4,5B). |
| 1 | mouse button mask: 01=Left 02=Right 04=Middle 08=Back(X1) 10=Forward(X2) | host pseudo-VKs 0xF0..0xF4 |
| 4 | signed s8 amount | host pseudo-VK 0xF5 (+) / 0xF6 (-), magnitude in host byte1; b2 = +n or -n (two's complement). the host mouse-key mask check (0x41e230) maps mask bits 0x01..0x40 to 0xF0..0xF6, so 0xF5/0xF6 are mask bits 0x20/0x40, so [INFER] type 4 = wheel (+ = up). Not recordable: host mouse-key mask [0x601568] is constant 3 (Left/Right only). |
| 3 | signed s8 amount | host pseudo-VK 0xF8 (+) / 0xF7 (-); [UNK] axis (probably relative X or Y). Not producible from the UI. |
| 2 | signed s8 amount | host pseudo-VK 0xFA (+) / 0xF9 (-); [UNK] axis. Not producible from the UI. |
HID keyboard table used for type 5 (hid=vk): 29=1b 3a..45=70..7b(F1..F12) 04..1d=41..5a(A..Z) 1e..26=31..39 27=30 2b=09 39=14 28=0d 2a=08 2c=20 2f=db 30=dd 31=dc 33=ba 34=de 36=bc 37=be 38=bf 35=c0 2e=bb 2d=bd 46=2c 47=91 48=13 49=2d 4a=24 4b=21 4c=2e 4d=23 4e=22 52=26 51=28 50=25 4f=27 59..61=61..69 (numpad 1..9) 62=60 (numpad 0) 57=6b 56=6d 55=6a 54=6f 53=90 58=0d 63=6e 65=5d; e0=a2 e1=a0 e2=a4 e3=5b e4=a3 e5=a1 e6=a5 e7=5c. The VKs listed as type 6 above never reach it.
Emulated example (host events: A down d=50; A up d=0; LMB down d=0; LMB up d=1000; Ctrl down d=4095; Ctrl up d=5000(wraps, no clamp in writer); wheel+3 d=10; wheel-3 d=10; F1 down d=0x123):
`00 09 | 50 32 04 | d0 01 04 | 10 01 01 | 93 e8 01 | 6f ff 01 | e3 88 01 | 40 0a 03 | 40 0a fd | 51 23 3a` (length 29). Reader on those bytes returned count 9 and the original events (modifier folded to Ctrl-left, delay 5000 -> 904).
Matrix entry for a macro key (0x40a9d0 class 5, lines 0x40ac6c..0x40acc2): `70 <id> <mode> <count>`, id = macro buffer 1..20 (OR-ed in by Apply 0x40b580), mode: 01 = cycle `count` times, 02 = until key released, 04 = until any key pressed (host 0/1/2), count = host byte (min 1). Reader 0x431538..: 01->mode0 (count read), 02->mode1, 04->mode2 (count ignored=1).
Host side: in-memory macro struct = .mck file record (1474 = 0x5c2 bytes): +0x14 name, +0x64 buffer id (dword), +0x68 loop count (byte), +0x6a..: up to 170 events of 8 bytes {u16 code (low byte = pseudo-VK/VK, for 0xF5.. high byte = magnitude), u16 down(1)/up(0), u32 delay_ms}. Recorder callback 0x41b540: keyboard from PreTranslateMessage 0x41e020 (VK; right Ctrl/Alt/Shift mapped to A3/A5/A1), flag 0x80 = up; maximum 168 events ("number of key has reached its maximum"), delay since previous event, clamped [MinUIDelay=1, 4095].
Slot limit: Apply (0x40c0c9..0x40c0d5) requires nMacroNum + nBulletNum <= 20; matrix codes whose b0 is 0x6n ("bullet" entries) are renumbered by 0x40b340 (low nibble = running counter) and count against the same 20, so the usable macro count is 20 minus the number of 0x6n entries.
Safety: do not write a macro slot until hardware readback of an existing slot (cmd 0x31) confirms the layout above (count BE at data[1..2]).

### 13.2 Matrix function class 0x50 and UI ids (0x601xxx text table via name function 0x43cb60) [CODE]
Mapping hw (reader 0x442a80) <-> UI id (writer 0x40a9d0) <-> text key (name function 0x43cb60 switch on id-0x11) <-> English text:
| hw bytes | UI id | text key | English |
|---|---|---|---|
| 50 00 (reader) / 50 01 (writer) | 0x80000a2 | tc_key_off | Disable |
| 50 02 | 0x80000a7 | tc_rgb | RGB ON/OFF |
| 50 04 | 0x80000ac | tc_reportsw | Polling rate switch |
| 50 06 | 0x80000ab | tc_msg31 (global 0x601c50, confirmed by loader push at 0x42dc9f..0x42dcd4) | "Switch mode" (default of K16, top rear button; the id is also the placeholder "default key slot", handler 0x4133a0) (superseded: it is the underside Off/On/Eco switch, per the owner) |
| 50 07 | 0x80000ae | tc_rgbsw | RGB Switch |
| 50 08 (reader only) | 0x80000c2 | none (empty name) | [UNK]; writer never emits it |
| (none) | 0x80000b0 | tc_prosw | Profile Switch: no hardware code exists in reader/writer (ShowProSw=0) |
| 50 03, 50 05, 50 09.. | - | - | not handled by the app |
Other ids: 0x80000a3 tc_shift "Keystroke" (no hw writer path), 0x80000a4 tc_fire "Fire key" (hw 32 <hid> <interval> <count>), 0x80000a6 tc_snipe "DPI Lock - n" (hw 42), 0x80000a8/a9/aa tc_dpiadd/dpisub/dpiloop (41 01/02/00), 0x80000ad tc_customkey (hw 44 33 22 11 placeholder = raw custom code), 0x1000017 tc_three "Three click", 0x1000011/13/12/14/15/16/18 left/right/middle/forward/back/double-click/R-double-click. Class 0xb items (0xb00000n) come from a 4-entry custom text list at 0x601d4c.
Cfg `SnipMenu=1,10,0,1,...,9` is NOT a menu-item selector: parsed at 0x441217 into [0x5fb7f4] (message "Dpi lock menus > 15" if count byte [0x5fb7f5] > 15); it lists the DPI-lock menu entries (count 10, indices 0..9). The assignment menu builder is 0x413a30: fixed items Left, Right, Middle, Forward, Back, Three click, RGB on/off (if [0x5f025c]), Fire key, Key combination, Custom (if [0x5fb98c]), Disable, Macro/Multimedia/Browser submenus (classes 5/4/..), DPI+/-/loop. Items 0xab/0xac/0xae/0xc2 are never offered in the menu: 50 06 is only the default; preserve any 50 xx read from the device.

### 13.3 Media and browser keys (hw class 0x22, a bitmap, NOT keyboard keys) [CODE]
Emulated 0x40a9d0 (classes 3 and 4 give identical output; reader 0x442a80 always returns class 4). Correction to section 5: 0x22 is a consumer-control bitmap `22 b1 b2 b3`; the Left/Home/PgUp key interpretation there was wrong.
| UI id (class 4 / 3) | text | hw bytes |
|---|---|---|
| 0x04000021 | Media Player (tc_kbmedia_msel) | 22 00 01 00 |
| 0x04000022 | Play/Pause | 22 08 00 00 |
| 0x04000023 | Stop playing | 22 04 00 00 |
| 0x04000024 | Previous | 22 02 00 00 |
| 0x04000025 | Next | 22 01 00 00 |
| 0x04000026 | Volume up | 22 40 00 00 |
| 0x04000027 | Volume down | 22 80 00 00 |
| 0x04000028 | Mute | 22 10 00 00 |
| 0x04000030 | Email | 22 00 10 00 |
| 0x04000031 | Calculator | 22 00 20 00 |
| 0x04000032 | Explorer / My computer | 22 00 02 00 |
| 0x04000033 | Search | 22 00 00 01 |
| 0x04000034 | WWW home | 22 00 00 02 |
| 0x04000035 | WWW back | 22 00 00 04 |
| 0x04000036 | WWW forward | 22 00 00 08 |
| 0x04000037 | WWW stop | 22 00 00 10 |
| 0x04000038 | Refresh | 22 00 00 20 |
| 0x04000039 | Favorites | 22 00 00 40 |
Bit view: b1 {01 Next, 02 Prev, 04 Stop, 08 Play/Pause, 10 Mute, 40 Vol+, 80 Vol-} (20 unused), b2 {01 Media player, 02 Explorer, 10 Email, 20 Calculator}, b3 {01 Search, 02 Home, 04 Back, 08 Forward, 10 Stop, 20 Refresh, 40 Favorites}. Any other bit combination is rejected by the reader (returns "unknown key"). One bit per entry.

### 13.4 LED mode byte (general block offset 0x3d) [CODE unless noted]
* Effect list = array of 10 strings at 0x601cc4, element i = text key `tc_led_mode{i+1}` (loader 0x42ed43): 0 Colorful Streaming, 1 Steady, 2 Breathing, 3 Colorful Tail, 4 Neon, 5 Colorful Steady, 6 Flicker, 7 Stars twinkle, 8 Wave, 9 LED OFF.
* Writer 0x40b980: byte[0x3d] = nCurMode+1 (1..10) EXCEPT when nCurMode == OFFIndex (global [0x5f026c] from Cfg `OFFIndex`, default -1 meaning last list item) -> byte = 0, and in that case no per-effect slot is touched. Byte [0x90]=0xA5 is also written. Reader 0x442532: byte 0 -> nCurMode = OFFIndex (or last item); else nCurMode = byte-1.
* List filter (UI builder 0x4163f0, loop 0x416a13): item i is HIDDEN if (LedMask & (1<<i)) != 0. LedMask is read with GetPrivateProfileIntW (0x440a28..0x440a34) and it is UNDETERMINED statically whether "0xFF8" parses as 0xFF8 or 0 (decimal-only parser gives 0; an NT-style base-0 parser honours "0x"). Note: the Cfg `MacroHasMsKey=0x07` is NOT evidence either way: its result is stored in [0x5f0300] and never read (the macro mouse-key mask [0x601568] is the constant 3 set at 0x41766d, i.e. only Left/Right accepted in macros).
  - Interpretation A (mask honoured as hex, slightly more self-consistent: it also hides the OFF index 8): only list items 0..2 (Colorful Streaming, Steady, Breathing) are shown; OFFIndex=8 never matches; the vendor app only ever writes byte[0x3d] in {1,2,3} and touches slots 1..3.
  - Interpretation B (mask = 0): all 10 are shown and the 9th entry ("Wave", index 8) is treated as OFF (byte 0) while "LED OFF" (index 9) would write byte 10 - internally inconsistent Cfg (likely copied from another SKU).
  - Consequence: the vendor app is only proven to exercise byte 1..3 (A) ; bytes 0 and 4..10 are NOT confirmed to be accepted/meaningful by this firmware (the populated slots 4..10 in the dump are supporting evidence only). Before exposing effects 4..10 or "off" via byte 0, do a hardware read-back-and-restore test (write, read back, restore original block). Hardware-confirmed so far: byte 1 = Colorful Streaming.
* Per-effect slot = list position + 1 (slot 1..10 as in section 4 table, written for every list item except when current mode is OFF); slot content uses HW tables LightHW/SpeedHW which default to a copy of LightUI/SpeedUI = identity 0,1,2,3,4 (Cfg lacks LightHW/SpeedHW) [CODE: memcpy 0x4402fe/0x4403db], so brightness/speed nibble value = UI level 0..4.

### 13.5 Notify input report 7 [CODE: reader thread 0x409530, handler OnDeviceBehavior 0x434870 via message-map entry 0x5a4a70 -> WM 0x7EB]
Report: `07 <type> b2 b3 b4 b5 b6 ...` (8 bytes). wParam = type | b2<<8 | b3<<16 | b4<<24 for ordinary types; for types 0x20/0x21 wParam = type | b2<<8 | ((b4<<4)|(b3&0xF))<<16 | ((b6<<4)|(b5&0xF))<<24. Type 0 is ignored. Handler acts only when the host's current profile index [0x6015a4] >= 0 and a device object exists.
| type | meaning | args |
|---|---|---|
| 0x10, 0x11 | DPI stage changed (OSD "DPI-n" or "X n / Y n" popup) | b3 & 0xF = new stage number, 1-based among ENABLED stages (same convention as general block B3 high nibble); the two values differ only by source (0x10 vs 0x11 [UNK], handled identically) |
| 0x20, 0x21 | LED effect changed (RGB Switch key) | b2 = LED mode byte (0 = off, else effect number as in 13.4), b5 & 0xF (<=7) = per-effect parameter stored in the host mode record (+0x1f0, colour/level index [INFER]) |
| 0x40, 0x41 | profile/connection-mode switch | no args used; app starts a 1200 ms timer and re-syncs (re-reads general block and matrix) |
| other | ignored by the app ([UNK] battery pushes etc.; battery is polled with cmd 0x90 every 30 s) |
Item resolved vs earlier "unresolved" list (section 11): macro event types/count header, LED mode mapping, 0x50 names, notify types, media codes. Still unresolved: meaning of types 2/3 axes, 50 08, 0x10 vs 0x11 and 0x20 vs 0x21, firmware delay semantics (before/after), bytes 0x86..0x8f of the general block.
