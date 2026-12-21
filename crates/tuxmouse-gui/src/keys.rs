//! Keyboard tables: HID keyboard usages and their human-readable names.
//! Qt's `nativeScanCode` on Linux (X11 and Wayland) is the XKB keycode, i.e.
//! the evdev code + 8; it is mapped to HID through `tuxmouse_core::keys`.

use tuxmouse_core::model::{MediaKey, Modifiers, MouseButton};

/// (HID usage, evdev code, name)
const TABLE: &[(u8, u16, &str)] = &[
    (0x04, 30, "A"),
    (0x05, 48, "B"),
    (0x06, 46, "C"),
    (0x07, 32, "D"),
    (0x08, 18, "E"),
    (0x09, 33, "F"),
    (0x0a, 34, "G"),
    (0x0b, 35, "H"),
    (0x0c, 23, "I"),
    (0x0d, 36, "J"),
    (0x0e, 37, "K"),
    (0x0f, 38, "L"),
    (0x10, 50, "M"),
    (0x11, 49, "N"),
    (0x12, 24, "O"),
    (0x13, 25, "P"),
    (0x14, 16, "Q"),
    (0x15, 19, "R"),
    (0x16, 31, "S"),
    (0x17, 20, "T"),
    (0x18, 22, "U"),
    (0x19, 47, "V"),
    (0x1a, 17, "W"),
    (0x1b, 45, "X"),
    (0x1c, 21, "Y"),
    (0x1d, 44, "Z"),
    (0x1e, 2, "1"),
    (0x1f, 3, "2"),
    (0x20, 4, "3"),
    (0x21, 5, "4"),
    (0x22, 6, "5"),
    (0x23, 7, "6"),
    (0x24, 8, "7"),
    (0x25, 9, "8"),
    (0x26, 10, "9"),
    (0x27, 11, "0"),
    (0x28, 28, "Enter"),
    (0x29, 1, "Esc"),
    (0x2a, 14, "Backspace"),
    (0x2b, 15, "Tab"),
    (0x2c, 57, "Space"),
    (0x2d, 12, "-"),
    (0x2e, 13, "="),
    (0x2f, 26, "["),
    (0x30, 27, "]"),
    (0x31, 43, "\\"),
    (0x33, 39, ";"),
    (0x34, 40, "'"),
    (0x35, 41, "`"),
    (0x36, 51, ","),
    (0x37, 52, "."),
    (0x38, 53, "/"),
    (0x39, 58, "Caps Lock"),
    (0x3a, 59, "F1"),
    (0x3b, 60, "F2"),
    (0x3c, 61, "F3"),
    (0x3d, 62, "F4"),
    (0x3e, 63, "F5"),
    (0x3f, 64, "F6"),
    (0x40, 65, "F7"),
    (0x41, 66, "F8"),
    (0x42, 67, "F9"),
    (0x43, 68, "F10"),
    (0x44, 87, "F11"),
    (0x45, 88, "F12"),
    (0x46, 99, "Print Screen"),
    (0x47, 70, "Scroll Lock"),
    (0x48, 119, "Pause"),
    (0x49, 110, "Insert"),
    (0x4a, 102, "Home"),
    (0x4b, 104, "Page Up"),
    (0x4c, 111, "Delete"),
    (0x4d, 107, "End"),
    (0x4e, 109, "Page Down"),
    (0x4f, 106, "Right"),
    (0x50, 105, "Left"),
    (0x51, 108, "Down"),
    (0x52, 103, "Up"),
    (0x53, 69, "Num Lock"),
    (0x54, 98, "KP /"),
    (0x55, 55, "KP *"),
    (0x56, 74, "KP −"),
    (0x57, 78, "KP +"),
    (0x58, 96, "KP Enter"),
    (0x59, 79, "KP 1"),
    (0x5a, 80, "KP 2"),
    (0x5b, 81, "KP 3"),
    (0x5c, 75, "KP 4"),
    (0x5d, 76, "KP 5"),
    (0x5e, 77, "KP 6"),
    (0x5f, 71, "KP 7"),
    (0x60, 72, "KP 8"),
    (0x61, 73, "KP 9"),
    (0x62, 82, "KP 0"),
    (0x63, 83, "KP ."),
    (0x64, 86, "<>"),
    (0x65, 127, "Menu"),
    (0x68, 183, "F13"),
    (0x69, 184, "F14"),
    (0x6a, 185, "F15"),
    (0x6b, 186, "F16"),
    (0x6c, 187, "F17"),
    (0x6d, 188, "F18"),
    (0x6e, 189, "F19"),
    (0x6f, 190, "F20"),
    (0x70, 191, "F21"),
    (0x71, 192, "F22"),
    (0x72, 193, "F23"),
    (0x73, 194, "F24"),
    (0xe0, 29, "Ctrl"),
    (0xe1, 42, "Shift"),
    (0xe2, 56, "Alt"),
    (0xe3, 125, "Super"),
    (0xe4, 97, "Right Ctrl"),
    (0xe5, 54, "Right Shift"),
    (0xe6, 100, "AltGr"),
    (0xe7, 126, "Right Super"),
];

/// HID usage for a Qt `nativeScanCode` (XKB keycode = evdev + 8).
pub fn hid_from_scancode(scancode: u32) -> Option<u8> {
    tuxmouse_core::keys::gtk_keycode_to_hid(scancode)
}

/// Display name of a HID keyboard usage.
pub fn hid_name(usage: u8) -> String {
    TABLE
        .iter()
        .find(|(h, _, _)| *h == usage)
        .map(|(_, _, n)| (*n).to_string())
        .unwrap_or_else(|| format!("Key 0x{usage:02X}"))
}

pub fn is_modifier(usage: u8) -> bool {
    (0xe0..=0xe7).contains(&usage)
}

/// Modifier bit for a modifier usage (HID boot layout: bit n = usage 0xe0 + n).
pub fn modifier_bit(usage: u8) -> u8 {
    if is_modifier(usage) {
        1 << (usage - 0xe0)
    } else {
        0
    }
}

/// Names of the modifiers in a mask, left/right merged where unambiguous.
pub fn modifier_names(m: Modifiers) -> Vec<&'static str> {
    let b = m.0;
    let mut v = Vec::new();
    if b & (Modifiers::LCTRL | Modifiers::RCTRL) != 0 {
        v.push("Ctrl");
    }
    if b & (Modifiers::LSHIFT | Modifiers::RSHIFT) != 0 {
        v.push("Shift");
    }
    if b & Modifiers::LALT != 0 {
        v.push("Alt");
    }
    if b & Modifiers::RALT != 0 {
        v.push("AltGr");
    }
    if b & (Modifiers::LSUPER | Modifiers::RSUPER) != 0 {
        v.push("Super");
    }
    v
}

/// Chip labels of a key combination, e.g. ["Ctrl", "Shift", "A"].
pub fn combo_parts(m: Modifiers, keys: [u8; 2]) -> Vec<String> {
    let mut v: Vec<String> = modifier_names(m).into_iter().map(String::from).collect();
    v.extend(keys.iter().filter(|k| **k != 0).map(|k| hid_name(*k)));
    v
}

pub fn mouse_button_name(b: MouseButton) -> &'static str {
    match b {
        MouseButton::Left => "Left click",
        MouseButton::Right => "Right click",
        MouseButton::Middle => "Middle click",
        MouseButton::Back => "Back",
        MouseButton::Forward => "Forward",
    }
}

pub const MOUSE_BUTTONS: [MouseButton; 5] = [
    MouseButton::Left,
    MouseButton::Right,
    MouseButton::Middle,
    MouseButton::Back,
    MouseButton::Forward,
];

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

pub fn media_name(k: MediaKey) -> &'static str {
    match k {
        MediaKey::PlayPause => "Play / Pause",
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

/// Caveat shown for media keys the mouse can only send in a way Linux ignores.
pub const MEDIA_WINDOWS_ONLY: &str =
    "Windows only — the mouse firmware sends this key in a way Linux ignores";

/// [`MEDIA_KEYS`] with the keys that work on Linux first (stable order otherwise).
pub fn media_keys_linux_first() -> Vec<MediaKey> {
    let (mut v, rest): (Vec<_>, Vec<_>) = MEDIA_KEYS
        .iter()
        .copied()
        .partition(|k| tuxmouse_core::keys::media_linux_support(*k));
    v.extend(rest);
    v
}

/// Dropdown label: the key name, marked when it only works on Windows.
pub fn media_label(k: MediaKey) -> String {
    if tuxmouse_core::keys::media_linux_support(k) {
        media_name(k).to_string()
    } else {
        // Short suffix: combo boxes elide long labels; the warning row says "only".
        format!("{} (Windows)", media_name(k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn media_keys_ordered_linux_first() {
        let v = media_keys_linux_first();
        assert_eq!(v.len(), MEDIA_KEYS.len());
        let first_win = v
            .iter()
            .position(|k| !tuxmouse_core::keys::media_linux_support(*k))
            .expect("some keys are Windows only");
        assert!(
            v[first_win..]
                .iter()
                .all(|k| !tuxmouse_core::keys::media_linux_support(*k))
        );
        assert_eq!(v[0], MediaKey::PlayPause);
        assert!(media_label(MediaKey::Email).contains("Windows"));
        assert!(!media_label(MediaKey::Mute).contains("Windows"));
    }

    #[test]
    fn keycode_mapping() {
        // Scan code 38 = evdev 30 = KEY_A = HID 0x04.
        assert_eq!(hid_from_scancode(38), Some(0x04));
        assert_eq!(hid_from_scancode(10), Some(0x1e)); // '1'
        assert_eq!(hid_from_scancode(37), Some(0xe0)); // left ctrl
        assert_eq!(hid_from_scancode(3), None);
        assert_eq!(hid_from_scancode(0), None); // offscreen platform
        // The GUI's name table agrees with the core evdev mapping.
        for (hid, evdev, _) in TABLE {
            assert_eq!(
                hid_from_scancode(u32::from(*evdev) + 8),
                Some(*hid),
                "{evdev}"
            );
        }
    }

    #[test]
    fn table_is_unique() {
        for (i, a) in TABLE.iter().enumerate() {
            for b in &TABLE[i + 1..] {
                assert_ne!(a.0, b.0);
                assert_ne!(a.1, b.1);
            }
        }
    }

    #[test]
    fn combo_labels() {
        let m = Modifiers(Modifiers::LCTRL | Modifiers::LSHIFT);
        assert_eq!(combo_parts(m, [0x04, 0]), vec!["Ctrl", "Shift", "A"]);
        assert_eq!(modifier_bit(0xe1), Modifiers::LSHIFT);
    }
}
