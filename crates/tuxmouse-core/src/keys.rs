//! Keyboard and consumer-page key tables.
//!
//! * HID keyboard usage names (usage page 0x07, usages `0x04..=0xE7`).
//! * Linux evdev keycode <-> HID usage mapping. GTK on X11/Wayland reports
//!   hardware keycodes as `evdev + 8`, see [`gtk_keycode_to_hid`].
//! * Modifier usage (`0xE0..=0xE7`) <-> [`Modifiers`] bit helpers.
//! * Consumer-page usage codes for [`MediaKey`].

use crate::model::{ButtonAction, MediaKey, Modifiers};

// ---------------------------------------------------------------------------
// HID keyboard usage names
// ---------------------------------------------------------------------------

/// `(usage, display name)` for every named keyboard-page usage in `0x04..=0xE7`.
/// Sorted by usage.
pub const HID_KEYS: &[(u8, &str)] = &[
    (0x04, "A"),
    (0x05, "B"),
    (0x06, "C"),
    (0x07, "D"),
    (0x08, "E"),
    (0x09, "F"),
    (0x0A, "G"),
    (0x0B, "H"),
    (0x0C, "I"),
    (0x0D, "J"),
    (0x0E, "K"),
    (0x0F, "L"),
    (0x10, "M"),
    (0x11, "N"),
    (0x12, "O"),
    (0x13, "P"),
    (0x14, "Q"),
    (0x15, "R"),
    (0x16, "S"),
    (0x17, "T"),
    (0x18, "U"),
    (0x19, "V"),
    (0x1A, "W"),
    (0x1B, "X"),
    (0x1C, "Y"),
    (0x1D, "Z"),
    (0x1E, "1"),
    (0x1F, "2"),
    (0x20, "3"),
    (0x21, "4"),
    (0x22, "5"),
    (0x23, "6"),
    (0x24, "7"),
    (0x25, "8"),
    (0x26, "9"),
    (0x27, "0"),
    (0x28, "Enter"),
    (0x29, "Esc"),
    (0x2A, "Backspace"),
    (0x2B, "Tab"),
    (0x2C, "Space"),
    (0x2D, "-"),
    (0x2E, "="),
    (0x2F, "["),
    (0x30, "]"),
    (0x31, "\\"),
    (0x32, "Non-US #"),
    (0x33, ";"),
    (0x34, "'"),
    (0x35, "`"),
    (0x36, ","),
    (0x37, "."),
    (0x38, "/"),
    (0x39, "Caps Lock"),
    (0x3A, "F1"),
    (0x3B, "F2"),
    (0x3C, "F3"),
    (0x3D, "F4"),
    (0x3E, "F5"),
    (0x3F, "F6"),
    (0x40, "F7"),
    (0x41, "F8"),
    (0x42, "F9"),
    (0x43, "F10"),
    (0x44, "F11"),
    (0x45, "F12"),
    (0x46, "Print Screen"),
    (0x47, "Scroll Lock"),
    (0x48, "Pause"),
    (0x49, "Insert"),
    (0x4A, "Home"),
    (0x4B, "Page Up"),
    (0x4C, "Delete"),
    (0x4D, "End"),
    (0x4E, "Page Down"),
    (0x4F, "Right"),
    (0x50, "Left"),
    (0x51, "Down"),
    (0x52, "Up"),
    (0x53, "Num Lock"),
    (0x54, "Keypad /"),
    (0x55, "Keypad *"),
    (0x56, "Keypad -"),
    (0x57, "Keypad +"),
    (0x58, "Keypad Enter"),
    (0x59, "Keypad 1"),
    (0x5A, "Keypad 2"),
    (0x5B, "Keypad 3"),
    (0x5C, "Keypad 4"),
    (0x5D, "Keypad 5"),
    (0x5E, "Keypad 6"),
    (0x5F, "Keypad 7"),
    (0x60, "Keypad 8"),
    (0x61, "Keypad 9"),
    (0x62, "Keypad 0"),
    (0x63, "Keypad ."),
    (0x64, "Non-US \\"),
    (0x65, "Application"),
    (0x66, "Power"),
    (0x67, "Keypad ="),
    (0x68, "F13"),
    (0x69, "F14"),
    (0x6A, "F15"),
    (0x6B, "F16"),
    (0x6C, "F17"),
    (0x6D, "F18"),
    (0x6E, "F19"),
    (0x6F, "F20"),
    (0x70, "F21"),
    (0x71, "F22"),
    (0x72, "F23"),
    (0x73, "F24"),
    (0x74, "Execute"),
    (0x75, "Help"),
    (0x76, "Menu"),
    (0x77, "Select"),
    (0x78, "Stop"),
    (0x79, "Again"),
    (0x7A, "Undo"),
    (0x7B, "Cut"),
    (0x7C, "Copy"),
    (0x7D, "Paste"),
    (0x7E, "Find"),
    (0x7F, "Mute"),
    (0x80, "Volume Up"),
    (0x81, "Volume Down"),
    (0x82, "Locking Caps Lock"),
    (0x83, "Locking Num Lock"),
    (0x84, "Locking Scroll Lock"),
    (0x85, "Keypad ,"),
    (0x86, "Keypad = (AS/400)"),
    (0x87, "International 1 (Ro)"),
    (0x88, "International 2 (Kana)"),
    (0x89, "International 3 (Yen)"),
    (0x8A, "International 4 (Henkan)"),
    (0x8B, "International 5 (Muhenkan)"),
    (0x8C, "International 6"),
    (0x8D, "International 7"),
    (0x8E, "International 8"),
    (0x8F, "International 9"),
    (0x90, "Lang 1 (Hangul)"),
    (0x91, "Lang 2 (Hanja)"),
    (0x92, "Lang 3 (Katakana)"),
    (0x93, "Lang 4 (Hiragana)"),
    (0x94, "Lang 5 (Zenkaku/Hankaku)"),
    (0x95, "Lang 6"),
    (0x96, "Lang 7"),
    (0x97, "Lang 8"),
    (0x98, "Lang 9"),
    (0x99, "Alternate Erase"),
    (0x9A, "SysReq"),
    (0x9B, "Cancel"),
    (0x9C, "Clear"),
    (0x9D, "Prior"),
    (0x9E, "Return"),
    (0x9F, "Separator"),
    (0xA0, "Out"),
    (0xA1, "Oper"),
    (0xA2, "Clear/Again"),
    (0xA3, "CrSel"),
    (0xA4, "ExSel"),
    (0xE0, "Left Ctrl"),
    (0xE1, "Left Shift"),
    (0xE2, "Left Alt"),
    (0xE3, "Left Super"),
    (0xE4, "Right Ctrl"),
    (0xE5, "Right Shift"),
    (0xE6, "Right Alt"),
    (0xE7, "Right Super"),
    // 0xE8..=0xFB are not defined by the HID keyboard page, but Linux's `hid_keyboard[]`
    // translates them to consumer keys; the M811 media keys use them (see `media_linux_usage`).
    (0xE8, "Play/Pause (media)"),
    (0xE9, "Stop (media)"),
    (0xEA, "Previous track (media)"),
    (0xEB, "Next track (media)"),
    (0xEC, "Eject (media)"),
    (0xED, "Volume up (media)"),
    (0xEE, "Volume down (media)"),
    (0xEF, "Mute (media)"),
    (0xF0, "Web home (media)"),
    (0xF1, "Web back (media)"),
    (0xF2, "Web forward (media)"),
    (0xF3, "Web stop (media)"),
    (0xF4, "Web search (media)"),
    (0xF5, "Scroll up (media)"),
    (0xF6, "Scroll down (media)"),
    (0xF7, "Edit (media)"),
    (0xF8, "Sleep (media)"),
    (0xF9, "Lock screen (media)"),
    (0xFA, "Web refresh (media)"),
    (0xFB, "Calculator (media)"),
];

/// Display name of a HID keyboard usage, or `None` if unassigned/unknown.
/// Usage 0 ("no key") also yields `None`.
pub fn hid_name(usage: u8) -> Option<&'static str> {
    HID_KEYS
        .binary_search_by_key(&usage, |(u, _)| *u)
        .ok()
        .map(|i| HID_KEYS[i].1)
}

/// Like [`hid_name`] but never fails: unknown usages become `Key 0xNN`.
pub fn hid_display(usage: u8) -> String {
    match hid_name(usage) {
        Some(n) => n.to_string(),
        None if usage == 0 => "None".to_string(),
        None => format!("Key 0x{usage:02X}"),
    }
}

/// Whether `usage` is a valid, named keyboard usage.
pub fn is_known_hid(usage: u8) -> bool {
    hid_name(usage).is_some()
}

// ---------------------------------------------------------------------------
// Modifiers
// ---------------------------------------------------------------------------

/// First modifier usage (Left Ctrl).
pub const HID_MODIFIER_FIRST: u8 = 0xE0;
/// Last modifier usage (Right Super).
pub const HID_MODIFIER_LAST: u8 = 0xE7;

pub fn is_modifier_usage(usage: u8) -> bool {
    (HID_MODIFIER_FIRST..=HID_MODIFIER_LAST).contains(&usage)
}

/// Modifier bit (as in [`Modifiers`]) for a modifier usage `0xE0..=0xE7`.
pub fn modifier_bit_for_usage(usage: u8) -> Option<u8> {
    is_modifier_usage(usage).then(|| 1u8 << (usage - HID_MODIFIER_FIRST))
}

/// Modifier usage for a *single* modifier bit; `None` for 0 or multi-bit masks.
pub fn modifier_usage_for_bit(bit: u8) -> Option<u8> {
    (bit.count_ones() == 1).then(|| HID_MODIFIER_FIRST + bit.trailing_zeros() as u8)
}

/// All modifier usages set in `m`, in bit order (Left Ctrl first).
pub fn modifiers_to_usages(m: Modifiers) -> Vec<u8> {
    (0..8)
        .filter(|i| m.0 & (1 << i) != 0)
        .map(|i| HID_MODIFIER_FIRST + i)
        .collect()
}

/// Folds modifier usages into a bitmask; non-modifier usages are ignored.
pub fn usages_to_modifiers(usages: &[u8]) -> Modifiers {
    Modifiers(
        usages
            .iter()
            .filter_map(|u| modifier_bit_for_usage(*u))
            .fold(0, |a, b| a | b),
    )
}

impl Modifiers {
    pub const NONE: Modifiers = Modifiers(0);
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    /// True when every bit of `mask` (e.g. [`Modifiers::LCTRL`]) is set.
    pub fn contains(self, mask: u8) -> bool {
        self.0 & mask == mask
    }
    /// Returns a copy with `mask` additionally set.
    pub fn with(self, mask: u8) -> Modifiers {
        Modifiers(self.0 | mask)
    }
}

// ---------------------------------------------------------------------------
// evdev <-> HID
// ---------------------------------------------------------------------------

/// `(evdev KEY_* code, HID keyboard usage)`. Sorted by evdev code.
pub const EVDEV_TO_HID: &[(u16, u8)] = &[
    (1, 0x29),   // ESC
    (2, 0x1E),   // 1
    (3, 0x1F),   // 2
    (4, 0x20),   // 3
    (5, 0x21),   // 4
    (6, 0x22),   // 5
    (7, 0x23),   // 6
    (8, 0x24),   // 7
    (9, 0x25),   // 8
    (10, 0x26),  // 9
    (11, 0x27),  // 0
    (12, 0x2D),  // MINUS
    (13, 0x2E),  // EQUAL
    (14, 0x2A),  // BACKSPACE
    (15, 0x2B),  // TAB
    (16, 0x14),  // Q
    (17, 0x1A),  // W
    (18, 0x08),  // E
    (19, 0x15),  // R
    (20, 0x17),  // T
    (21, 0x1C),  // Y
    (22, 0x18),  // U
    (23, 0x0C),  // I
    (24, 0x12),  // O
    (25, 0x13),  // P
    (26, 0x2F),  // LEFTBRACE
    (27, 0x30),  // RIGHTBRACE
    (28, 0x28),  // ENTER
    (29, 0xE0),  // LEFTCTRL
    (30, 0x04),  // A
    (31, 0x16),  // S
    (32, 0x07),  // D
    (33, 0x09),  // F
    (34, 0x0A),  // G
    (35, 0x0B),  // H
    (36, 0x0D),  // J
    (37, 0x0E),  // K
    (38, 0x0F),  // L
    (39, 0x33),  // SEMICOLON
    (40, 0x34),  // APOSTROPHE
    (41, 0x35),  // GRAVE
    (42, 0xE1),  // LEFTSHIFT
    (43, 0x31),  // BACKSLASH
    (44, 0x1D),  // Z
    (45, 0x1B),  // X
    (46, 0x06),  // C
    (47, 0x19),  // V
    (48, 0x05),  // B
    (49, 0x11),  // N
    (50, 0x10),  // M
    (51, 0x36),  // COMMA
    (52, 0x37),  // DOT
    (53, 0x38),  // SLASH
    (54, 0xE5),  // RIGHTSHIFT
    (55, 0x55),  // KPASTERISK
    (56, 0xE2),  // LEFTALT
    (57, 0x2C),  // SPACE
    (58, 0x39),  // CAPSLOCK
    (59, 0x3A),  // F1
    (60, 0x3B),  // F2
    (61, 0x3C),  // F3
    (62, 0x3D),  // F4
    (63, 0x3E),  // F5
    (64, 0x3F),  // F6
    (65, 0x40),  // F7
    (66, 0x41),  // F8
    (67, 0x42),  // F9
    (68, 0x43),  // F10
    (69, 0x53),  // NUMLOCK
    (70, 0x47),  // SCROLLLOCK
    (71, 0x5F),  // KP7
    (72, 0x60),  // KP8
    (73, 0x61),  // KP9
    (74, 0x56),  // KPMINUS
    (75, 0x5C),  // KP4
    (76, 0x5D),  // KP5
    (77, 0x5E),  // KP6
    (78, 0x57),  // KPPLUS
    (79, 0x59),  // KP1
    (80, 0x5A),  // KP2
    (81, 0x5B),  // KP3
    (82, 0x62),  // KP0
    (83, 0x63),  // KPDOT
    (85, 0x94),  // ZENKAKUHANKAKU
    (86, 0x64),  // 102ND
    (87, 0x44),  // F11
    (88, 0x45),  // F12
    (89, 0x87),  // RO
    (90, 0x92),  // KATAKANA
    (91, 0x93),  // HIRAGANA
    (92, 0x8A),  // HENKAN
    (93, 0x88),  // KATAKANAHIRAGANA
    (94, 0x8B),  // MUHENKAN
    (95, 0x8C),  // KPJPCOMMA
    (96, 0x58),  // KPENTER
    (97, 0xE4),  // RIGHTCTRL
    (98, 0x54),  // KPSLASH
    (99, 0x46),  // SYSRQ (Print Screen)
    (100, 0xE6), // RIGHTALT
    (102, 0x4A), // HOME
    (103, 0x52), // UP
    (104, 0x4B), // PAGEUP
    (105, 0x50), // LEFT
    (106, 0x4F), // RIGHT
    (107, 0x4D), // END
    (108, 0x51), // DOWN
    (109, 0x4E), // PAGEDOWN
    (110, 0x49), // INSERT
    (111, 0x4C), // DELETE
    (113, 0x7F), // MUTE
    (114, 0x81), // VOLUMEDOWN
    (115, 0x80), // VOLUMEUP
    (116, 0x66), // POWER
    (117, 0x67), // KPEQUAL
    (119, 0x48), // PAUSE
    (121, 0x85), // KPCOMMA
    (122, 0x90), // HANGEUL
    (123, 0x91), // HANJA
    (124, 0x89), // YEN
    (125, 0xE3), // LEFTMETA
    (126, 0xE7), // RIGHTMETA
    (127, 0x65), // COMPOSE (Application)
    (128, 0x78), // STOP
    (129, 0x79), // AGAIN
    (131, 0x7A), // UNDO
    (133, 0x7C), // COPY
    (135, 0x7D), // PASTE
    (136, 0x7E), // FIND
    (137, 0x7B), // CUT
    (138, 0x75), // HELP
    (139, 0x76), // MENU
    (183, 0x68), // F13
    (184, 0x69), // F14
    (185, 0x6A), // F15
    (186, 0x6B), // F16
    (187, 0x6C), // F17
    (188, 0x6D), // F18
    (189, 0x6E), // F19
    (190, 0x6F), // F20
    (191, 0x70), // F21
    (192, 0x71), // F22
    (193, 0x72), // F23
    (194, 0x73), // F24
    (210, 0x46), // PRINT (Print Screen)
];

/// Offset between evdev keycodes and X11/Wayland (GTK) hardware keycodes.
pub const GTK_KEYCODE_OFFSET: u32 = 8;

/// Linux evdev keycode -> HID keyboard usage.
pub fn evdev_to_hid(code: u16) -> Option<u8> {
    EVDEV_TO_HID
        .binary_search_by_key(&code, |(c, _)| *c)
        .ok()
        .map(|i| EVDEV_TO_HID[i].1)
}

/// HID keyboard usage -> (preferred) evdev keycode.
pub fn hid_to_evdev(usage: u8) -> Option<u16> {
    // PRINT (210) is a duplicate of SYSRQ (99) for 0x46; the first hit wins.
    EVDEV_TO_HID
        .iter()
        .find(|(_, u)| *u == usage)
        .map(|(c, _)| *c)
}

/// GTK hardware keycode (`evdev + 8`) -> HID keyboard usage.
pub fn gtk_keycode_to_hid(keycode: u32) -> Option<u8> {
    let evdev = keycode.checked_sub(GTK_KEYCODE_OFFSET)?;
    evdev_to_hid(u16::try_from(evdev).ok()?)
}

// ---------------------------------------------------------------------------
// Consumer page / media keys
// ---------------------------------------------------------------------------

/// All media keys, in UI order.
pub const MEDIA_KEYS: [MediaKey; 18] = [
    MediaKey::PlayPause,
    MediaKey::Stop,
    MediaKey::Previous,
    MediaKey::Next,
    MediaKey::VolumeUp,
    MediaKey::VolumeDown,
    MediaKey::Mute,
    MediaKey::MediaPlayer,
    MediaKey::Email,
    MediaKey::Calculator,
    MediaKey::MyComputer,
    MediaKey::WebHome,
    MediaKey::WebSearch,
    MediaKey::WebRefresh,
    MediaKey::WebStop,
    MediaKey::WebForward,
    MediaKey::WebBack,
    MediaKey::WebFavorites,
];

/// Human label.
pub fn media_label(k: MediaKey) -> &'static str {
    match k {
        MediaKey::PlayPause => "Play/Pause",
        MediaKey::Stop => "Stop",
        MediaKey::Previous => "Previous track",
        MediaKey::Next => "Next track",
        MediaKey::VolumeUp => "Volume up",
        MediaKey::VolumeDown => "Volume down",
        MediaKey::Mute => "Mute",
        MediaKey::MediaPlayer => "Media player",
        MediaKey::Email => "Email",
        MediaKey::Calculator => "Calculator",
        MediaKey::MyComputer => "My computer",
        MediaKey::WebHome => "Web home",
        MediaKey::WebSearch => "Web search",
        MediaKey::WebRefresh => "Web refresh",
        MediaKey::WebStop => "Web stop",
        MediaKey::WebForward => "Web forward",
        MediaKey::WebBack => "Web back",
        MediaKey::WebFavorites => "Web favorites",
    }
}

/// HID consumer-page (0x0C) usage code.
pub fn media_usage(k: MediaKey) -> u16 {
    match k {
        MediaKey::PlayPause => 0xCD,
        MediaKey::Stop => 0xB7,
        MediaKey::Previous => 0xB6,
        MediaKey::Next => 0xB5,
        MediaKey::VolumeUp => 0xE9,
        MediaKey::VolumeDown => 0xEA,
        MediaKey::Mute => 0xE2,
        MediaKey::MediaPlayer => 0x183,
        MediaKey::Email => 0x18A,
        MediaKey::Calculator => 0x192,
        MediaKey::MyComputer => 0x194,
        MediaKey::WebHome => 0x223,
        MediaKey::WebSearch => 0x221,
        MediaKey::WebRefresh => 0x227,
        MediaKey::WebStop => 0x226,
        MediaKey::WebForward => 0x225,
        MediaKey::WebBack => 0x224,
        MediaKey::WebFavorites => 0x22A,
    }
}

/// Keyboard-page usage Linux's `hid_keyboard[]` maps to the media key's evdev code.
/// Two keys use the nearest available code rather than their exact name: Web search sends
/// 0xF4 (Linux "Find") and Web home sends 0xF0 (Linux "WWW"); there is no closer usage.
/// The M811 sends these through its (working) keyboard report, as `21 00 <usage> 00`.
/// Hardware-verified for volume down (0xEE). `None` for keys with no such usage
/// (Media player, Email, My computer, Web favorites): those only work with the vendor's
/// consumer-bitmap encoding, which Linux ignores (mouse firmware quirk).
pub fn media_linux_usage(k: MediaKey) -> Option<u8> {
    Some(match k {
        MediaKey::PlayPause => 0xE8,
        MediaKey::Stop => 0xE9,
        MediaKey::Previous => 0xEA,
        MediaKey::Next => 0xEB,
        MediaKey::VolumeUp => 0xED,
        MediaKey::VolumeDown => 0xEE,
        MediaKey::Mute => 0xEF,
        MediaKey::WebHome => 0xF0,
        MediaKey::WebBack => 0xF1,
        MediaKey::WebForward => 0xF2,
        MediaKey::WebStop => 0xF3,
        MediaKey::WebSearch => 0xF4,
        MediaKey::WebRefresh => 0xFA,
        MediaKey::Calculator => 0xFB,
        MediaKey::MediaPlayer | MediaKey::Email | MediaKey::MyComputer | MediaKey::WebFavorites => {
            return None;
        }
    })
}

/// Inverse of [`media_linux_usage`]; additionally accepts the legacy `0x7F/0x80/0x81`
/// Mute / Volume up / Volume down keyboard usages.
pub fn media_from_linux_usage(usage: u8) -> Option<MediaKey> {
    match usage {
        0x7F => Some(MediaKey::Mute),
        0x80 => Some(MediaKey::VolumeUp),
        0x81 => Some(MediaKey::VolumeDown),
        _ => MEDIA_KEYS
            .iter()
            .copied()
            .find(|k| media_linux_usage(*k) == Some(usage)),
    }
}

/// Builds a keyboard binding. A single key without modifiers whose usage the mouse reads
/// back as a media key (`0x7F..=0x81`, `0xE8..=0xFB` that map to one) becomes
/// [`ButtonAction::Media`], so the stored binding is what the device reports after the
/// write. (`0x7F..=0x81` are normalised to the equivalent keyboard-path usage.)
pub fn key_binding(modifiers: Modifiers, keys: [u8; 2]) -> ButtonAction {
    if modifiers.0 == 0 && keys[1] == 0 {
        if let Some(k) = media_from_linux_usage(keys[0]) {
            return ButtonAction::Media(k);
        }
    }
    ButtonAction::Key { modifiers, keys }
}

/// Whether the key works on Linux (keyboard-path encoding). When `false`, the UI should
/// warn "works on Windows only (mouse firmware quirk)".
pub fn media_linux_support(k: MediaKey) -> bool {
    media_linux_usage(k).is_some()
}

/// Inverse of [`media_usage`].
pub fn media_from_usage(usage: u16) -> Option<MediaKey> {
    MEDIA_KEYS
        .iter()
        .copied()
        .find(|k| media_usage(*k) == usage)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linux_media_usages() {
        assert_eq!(media_linux_usage(MediaKey::VolumeDown), Some(0xEE));
        assert_eq!(media_linux_usage(MediaKey::Calculator), Some(0xFB));
        assert!(!media_linux_support(MediaKey::Email));
        assert!(media_linux_support(MediaKey::Mute));
        assert_eq!(media_from_linux_usage(0x81), Some(MediaKey::VolumeDown));
        assert_eq!(media_from_linux_usage(0xF4), Some(MediaKey::WebSearch));
        assert_eq!(media_from_linux_usage(0xEC), None);
        for k in MEDIA_KEYS {
            if let Some(u) = media_linux_usage(k) {
                assert_eq!(media_from_linux_usage(u), Some(k));
            }
        }
    }

    #[test]
    fn hid_table_sorted_unique_and_covers_main_block() {
        assert!(HID_KEYS.windows(2).all(|w| w[0].0 < w[1].0));
        for u in 0x04..=0xA4u8 {
            assert!(hid_name(u).is_some(), "missing usage {u:#04x}");
        }
        for u in 0xE0..=0xE7u8 {
            assert!(hid_name(u).is_some());
        }
        assert_eq!(hid_name(0x04), Some("A"));
        assert_eq!(hid_name(0x27), Some("0"));
        assert_eq!(hid_name(0x73), Some("F24"));
        assert_eq!(hid_name(0), None);
        assert_eq!(hid_display(0xB0), "Key 0xB0");
        assert_eq!(hid_display(0), "None");
    }

    #[test]
    fn key_binding_round_trips_through_media() {
        use crate::model::ButtonAction;
        // Every key in the table either stays a plain key or becomes the media key whose
        // keyboard-path usage re-encodes to a binding that reads back identically.
        for (u, _) in HID_KEYS {
            let a = key_binding(Modifiers(0), [*u, 0]);
            match a {
                ButtonAction::Media(k) => {
                    let w = media_linux_usage(k).expect("media from linux usage");
                    assert_eq!(key_binding(Modifiers(0), [w, 0]), ButtonAction::Media(k));
                }
                ButtonAction::Key { keys, .. } => {
                    assert_eq!(keys, [*u, 0]);
                    assert!(media_from_linux_usage(*u).is_none(), "0x{u:02X}");
                }
                _ => unreachable!(),
            }
        }
    }

    #[test]
    fn evdev_table_sorted_and_all_targets_named() {
        assert!(EVDEV_TO_HID.windows(2).all(|w| w[0].0 < w[1].0));
        for (c, u) in EVDEV_TO_HID {
            assert!(
                hid_name(*u).is_some(),
                "evdev {c} -> unnamed usage {u:#04x}"
            );
        }
    }

    #[test]
    fn evdev_mappings() {
        assert_eq!(evdev_to_hid(30), Some(0x04)); // A
        assert_eq!(evdev_to_hid(44), Some(0x1D)); // Z
        assert_eq!(evdev_to_hid(2), Some(0x1E)); // 1
        assert_eq!(evdev_to_hid(11), Some(0x27)); // 0
        assert_eq!(evdev_to_hid(59), Some(0x3A)); // F1
        assert_eq!(evdev_to_hid(88), Some(0x45)); // F12
        assert_eq!(evdev_to_hid(194), Some(0x73)); // F24
        assert_eq!(evdev_to_hid(28), Some(0x28)); // Enter
        assert_eq!(evdev_to_hid(82), Some(0x62)); // KP0
        assert_eq!(evdev_to_hid(29), Some(0xE0));
        assert_eq!(evdev_to_hid(126), Some(0xE7));
        assert_eq!(evdev_to_hid(0), None);
        assert_eq!(evdev_to_hid(9999), None);
    }

    #[test]
    fn letters_and_digits_complete() {
        // Every letter/digit/F1-F12 HID usage has exactly one evdev key.
        for u in (0x04..=0x27u8).chain(0x3A..=0x45) {
            assert!(hid_to_evdev(u).is_some(), "no evdev for {u:#04x}");
        }
        for u in 0x68..=0x73u8 {
            assert!(hid_to_evdev(u).is_some());
        }
    }

    #[test]
    fn evdev_hid_roundtrip() {
        for (c, u) in EVDEV_TO_HID {
            if *c == 210 {
                continue; // duplicate of SYSRQ
            }
            assert_eq!(hid_to_evdev(*u), Some(*c), "usage {u:#04x}");
        }
        assert_eq!(hid_to_evdev(0x46), Some(99));
        assert_eq!(evdev_to_hid(210), Some(0x46));
    }

    #[test]
    fn gtk_keycodes() {
        // GTK keycode 38 = evdev 30 = 'A'.
        assert_eq!(gtk_keycode_to_hid(38), Some(0x04));
        assert_eq!(gtk_keycode_to_hid(9), Some(0x29)); // Esc
        assert_eq!(gtk_keycode_to_hid(3), None);
        assert_eq!(gtk_keycode_to_hid(u32::MAX), None);
    }

    #[test]
    fn modifier_helpers() {
        assert_eq!(modifier_bit_for_usage(0xE0), Some(Modifiers::LCTRL));
        assert_eq!(modifier_bit_for_usage(0xE1), Some(Modifiers::LSHIFT));
        assert_eq!(modifier_bit_for_usage(0xE2), Some(Modifiers::LALT));
        assert_eq!(modifier_bit_for_usage(0xE3), Some(Modifiers::LSUPER));
        assert_eq!(modifier_bit_for_usage(0xE4), Some(Modifiers::RCTRL));
        assert_eq!(modifier_bit_for_usage(0xE7), Some(Modifiers::RSUPER));
        assert_eq!(modifier_bit_for_usage(0x04), None);
        assert_eq!(modifier_bit_for_usage(0xE8), None);
        assert_eq!(modifier_usage_for_bit(Modifiers::RALT), Some(0xE6));
        assert_eq!(modifier_usage_for_bit(0), None);
        assert_eq!(modifier_usage_for_bit(0x03), None);
        let m = Modifiers(Modifiers::LCTRL | Modifiers::RSHIFT);
        assert_eq!(modifiers_to_usages(m), vec![0xE0, 0xE5]);
        assert_eq!(usages_to_modifiers(&[0xE0, 0xE5, 0x04]), m);
        assert!(m.contains(Modifiers::LCTRL) && !m.contains(Modifiers::LALT));
        assert!(Modifiers::NONE.is_empty());
        assert_eq!(Modifiers::NONE.with(Modifiers::LALT), Modifiers(4));
        for bit in 0..8 {
            let u = HID_MODIFIER_FIRST + bit;
            assert_eq!(
                modifier_usage_for_bit(modifier_bit_for_usage(u).unwrap()),
                Some(u)
            );
        }
    }

    #[test]
    fn media_codes() {
        assert_eq!(media_usage(MediaKey::PlayPause), 0xCD);
        assert_eq!(media_usage(MediaKey::Stop), 0xB7);
        assert_eq!(media_usage(MediaKey::Previous), 0xB6);
        assert_eq!(media_usage(MediaKey::Next), 0xB5);
        assert_eq!(media_usage(MediaKey::VolumeUp), 0xE9);
        assert_eq!(media_usage(MediaKey::VolumeDown), 0xEA);
        assert_eq!(media_usage(MediaKey::Mute), 0xE2);
        assert_eq!(media_usage(MediaKey::MediaPlayer), 0x183);
        assert_eq!(media_usage(MediaKey::Email), 0x18A);
        assert_eq!(media_usage(MediaKey::Calculator), 0x192);
        assert_eq!(media_usage(MediaKey::MyComputer), 0x194);
        assert_eq!(media_usage(MediaKey::WebHome), 0x223);
        assert_eq!(media_usage(MediaKey::WebSearch), 0x221);
        assert_eq!(media_usage(MediaKey::WebRefresh), 0x227);
        assert_eq!(media_usage(MediaKey::WebStop), 0x226);
        assert_eq!(media_usage(MediaKey::WebForward), 0x225);
        assert_eq!(media_usage(MediaKey::WebBack), 0x224);
        assert_eq!(media_usage(MediaKey::WebFavorites), 0x22A);
    }

    #[test]
    fn media_roundtrip_and_labels_unique() {
        let mut labels = std::collections::HashSet::new();
        let mut codes = std::collections::HashSet::new();
        for k in MEDIA_KEYS {
            assert_eq!(media_from_usage(media_usage(k)), Some(k));
            assert!(labels.insert(media_label(k)));
            assert!(codes.insert(media_usage(k)));
        }
        assert_eq!(media_from_usage(0x1), None);
        assert_eq!(media_label(MediaKey::VolumeUp), "Volume up");
    }
}
