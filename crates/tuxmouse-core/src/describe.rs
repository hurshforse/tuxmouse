//! Human-readable descriptions of button actions and macro events.

use crate::keys::{hid_display, media_label};
use crate::model::{
    ButtonAction, MacroEvent, MacroRepeat, Modifiers, MouseButton, SpecialFunction,
};

/// Name of a mouse button as a physical button ("Left", "Back", ...).
pub fn mouse_button_name(b: MouseButton) -> &'static str {
    match b {
        MouseButton::Left => "Left",
        MouseButton::Right => "Right",
        MouseButton::Middle => "Middle",
        MouseButton::Back => "Back",
        MouseButton::Forward => "Forward",
    }
}

/// Names of the modifiers set in `m`, in HID bit order.
pub fn modifier_names(m: Modifiers) -> Vec<&'static str> {
    const NAMES: [(u8, &str); 8] = [
        (Modifiers::LCTRL, "Ctrl"),
        (Modifiers::LSHIFT, "Shift"),
        (Modifiers::LALT, "Alt"),
        (Modifiers::LSUPER, "Super"),
        (Modifiers::RCTRL, "Right Ctrl"),
        (Modifiers::RSHIFT, "Right Shift"),
        (Modifiers::RALT, "Right Alt"),
        (Modifiers::RSUPER, "Right Super"),
    ];
    NAMES
        .iter()
        .filter(|(bit, _)| m.0 & bit != 0)
        .map(|(_, n)| *n)
        .collect()
}

fn click_name(b: MouseButton) -> String {
    match b {
        MouseButton::Left | MouseButton::Right | MouseButton::Middle => {
            format!("{} click", mouse_button_name(b))
        }
        MouseButton::Back | MouseButton::Forward => format!("{} button", mouse_button_name(b)),
    }
}

/// Describes a [`ButtonAction`] for display, e.g. `Ctrl+Shift+A`.
///
/// Macro slots are shown 1-based ("Macro 1" is slot 0).
pub fn describe(action: &ButtonAction) -> String {
    match action {
        ButtonAction::Mouse(b) => match b {
            MouseButton::Back => "Back".to_string(),
            MouseButton::Forward => "Forward".to_string(),
            _ => click_name(*b),
        },
        ButtonAction::ScrollUp => "Scroll up".to_string(),
        ButtonAction::ScrollDown => "Scroll down".to_string(),
        ButtonAction::MultiClick {
            button,
            count,
            interval_ms,
        } => {
            let kind = match count {
                2 => "Double".to_string(),
                3 => "Triple".to_string(),
                n => format!("{n}x"),
            };
            format!(
                "{kind} {} ({interval_ms} ms)",
                click_name(*button).to_lowercase()
            )
        }
        ButtonAction::FireButton {
            button,
            count,
            interval_ms,
        } => {
            format!(
                "Fire {} x{count} ({interval_ms} ms)",
                click_name(*button).to_lowercase()
            )
        }
        ButtonAction::Key { modifiers, keys } => {
            let mut parts: Vec<String> = modifier_names(*modifiers)
                .into_iter()
                .map(String::from)
                .collect();
            parts.extend(keys.iter().filter(|k| **k != 0).map(|k| hid_display(*k)));
            if parts.is_empty() {
                "No key".to_string()
            } else {
                parts.join("+")
            }
        }
        ButtonAction::FireKey {
            key,
            count,
            interval_ms,
        } => {
            format!("Fire key {} x{count} ({interval_ms} ms)", hid_display(*key))
        }
        ButtonAction::Media(k) => media_label(*k).to_string(),
        ButtonAction::Special(s) => match s {
            SpecialFunction::DpiCycle => "DPI cycle".to_string(),
            SpecialFunction::DpiUp => "DPI +".to_string(),
            SpecialFunction::DpiDown => "DPI -".to_string(),
            SpecialFunction::DpiLock(v) => format!("DPI lock {v}"),
            SpecialFunction::LightingToggle => "Lighting on/off".to_string(),
            SpecialFunction::LightingCycle => "Lighting effect cycle".to_string(),
            SpecialFunction::PollingRateCycle => "Polling rate cycle".to_string(),
        },
        ButtonAction::Macro { slot, repeat } => {
            let how = match repeat {
                MacroRepeat::Times(1) => "once".to_string(),
                MacroRepeat::Times(n) => format!("{n} times"),
                MacroRepeat::WhileHeld => "while held".to_string(),
                MacroRepeat::UntilAnyPress => "until any press".to_string(),
            };
            format!("Macro {} \u{b7} {how}", u32::from(*slot) + 1)
        }
        ButtonAction::Disabled => "Disabled".to_string(),
        ButtonAction::Raw(b) => {
            // Keep at least two bytes; drop trailing zero padding beyond that.
            let mut n = b.len();
            while n > 2 && b[n - 1] == 0 {
                n -= 1;
            }
            let hex: Vec<String> = b[..n].iter().map(|x| format!("{x:02X}")).collect();
            if b[0] == 0x22 {
                format!("Vendor media code {} (not working on Linux)", hex.join(" "))
            } else {
                format!("Firmware function {}", hex.join(" "))
            }
        }
    }
}

/// Describes one macro event, e.g. `Key down A` or `Delay 50 ms`.
pub fn describe_macro_event(e: &MacroEvent) -> String {
    match e {
        MacroEvent::KeyDown(k) => format!("Key down {}", hid_display(*k)),
        MacroEvent::KeyUp(k) => format!("Key up {}", hid_display(*k)),
        MacroEvent::ButtonDown(b) => format!("{} button down", mouse_button_name(*b)),
        MacroEvent::ButtonUp(b) => format!("{} button up", mouse_button_name(*b)),
        MacroEvent::Delay(ms) => format!("Delay {ms} ms"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MediaKey;

    #[test]
    fn mouse_and_scroll() {
        assert_eq!(
            describe(&ButtonAction::Mouse(MouseButton::Left)),
            "Left click"
        );
        assert_eq!(
            describe(&ButtonAction::Mouse(MouseButton::Right)),
            "Right click"
        );
        assert_eq!(
            describe(&ButtonAction::Mouse(MouseButton::Middle)),
            "Middle click"
        );
        assert_eq!(describe(&ButtonAction::Mouse(MouseButton::Back)), "Back");
        assert_eq!(
            describe(&ButtonAction::Mouse(MouseButton::Forward)),
            "Forward"
        );
        assert_eq!(describe(&ButtonAction::ScrollUp), "Scroll up");
        assert_eq!(describe(&ButtonAction::ScrollDown), "Scroll down");
    }

    #[test]
    fn multi_and_fire() {
        let d = ButtonAction::MultiClick {
            button: MouseButton::Left,
            count: 2,
            interval_ms: 40,
        };
        assert_eq!(describe(&d), "Double left click (40 ms)");
        let t = ButtonAction::MultiClick {
            button: MouseButton::Right,
            count: 3,
            interval_ms: 30,
        };
        assert_eq!(describe(&t), "Triple right click (30 ms)");
        let f = ButtonAction::FireButton {
            button: MouseButton::Left,
            count: 5,
            interval_ms: 20,
        };
        assert_eq!(describe(&f), "Fire left click x5 (20 ms)");
        let k = ButtonAction::FireKey {
            key: 0x04,
            count: 3,
            interval_ms: 25,
        };
        assert_eq!(describe(&k), "Fire key A x3 (25 ms)");
    }

    #[test]
    fn keys() {
        let a = ButtonAction::Key {
            modifiers: Modifiers(Modifiers::LCTRL | Modifiers::LSHIFT),
            keys: [0x04, 0],
        };
        assert_eq!(describe(&a), "Ctrl+Shift+A");
        let b = ButtonAction::Key {
            modifiers: Modifiers(Modifiers::RALT),
            keys: [0, 0],
        };
        assert_eq!(describe(&b), "Right Alt");
        let c = ButtonAction::Key {
            modifiers: Modifiers(0),
            keys: [0x1E, 0],
        };
        assert_eq!(describe(&c), "1");
        let two = ButtonAction::Key {
            modifiers: Modifiers(0),
            keys: [0x04, 0x05],
        };
        assert_eq!(describe(&two), "A+B");
        let none = ButtonAction::Key {
            modifiers: Modifiers(0),
            keys: [0, 0],
        };
        assert_eq!(describe(&none), "No key");
        let unk = ButtonAction::Key {
            modifiers: Modifiers(0),
            keys: [0xB0, 0],
        };
        assert_eq!(describe(&unk), "Key 0xB0");
    }

    #[test]
    fn media_special_macro_misc() {
        assert_eq!(
            describe(&ButtonAction::Media(MediaKey::VolumeUp)),
            "Volume up"
        );
        assert_eq!(
            describe(&ButtonAction::Special(SpecialFunction::DpiUp)),
            "DPI +"
        );
        assert_eq!(
            describe(&ButtonAction::Special(SpecialFunction::DpiDown)),
            "DPI -"
        );
        assert_eq!(
            describe(&ButtonAction::Special(SpecialFunction::DpiCycle)),
            "DPI cycle"
        );
        assert_eq!(
            describe(&ButtonAction::Special(SpecialFunction::DpiLock(800))),
            "DPI lock 800"
        );
        assert_eq!(
            describe(&ButtonAction::Special(SpecialFunction::LightingToggle)),
            "Lighting on/off"
        );
        assert_eq!(
            describe(&ButtonAction::Special(SpecialFunction::LightingCycle)),
            "Lighting effect cycle"
        );
        assert_eq!(
            describe(&ButtonAction::Special(SpecialFunction::PollingRateCycle)),
            "Polling rate cycle"
        );
        assert_eq!(
            describe(&ButtonAction::Macro {
                slot: 2,
                repeat: MacroRepeat::WhileHeld
            }),
            "Macro 3 \u{b7} while held"
        );
        assert_eq!(
            describe(&ButtonAction::Macro {
                slot: 0,
                repeat: MacroRepeat::Times(1)
            }),
            "Macro 1 \u{b7} once"
        );
        assert_eq!(
            describe(&ButtonAction::Macro {
                slot: 0,
                repeat: MacroRepeat::Times(4)
            }),
            "Macro 1 \u{b7} 4 times"
        );
        assert_eq!(
            describe(&ButtonAction::Macro {
                slot: 1,
                repeat: MacroRepeat::UntilAnyPress
            }),
            "Macro 2 \u{b7} until any press"
        );
        assert_eq!(describe(&ButtonAction::Disabled), "Disabled");
        assert_eq!(
            describe(&ButtonAction::Raw([0x50, 0x06, 0, 0])),
            "Firmware function 50 06"
        );
        assert_eq!(
            describe(&ButtonAction::Raw([0x50, 0x06, 0x01, 0])),
            "Firmware function 50 06 01"
        );
        assert_eq!(
            describe(&ButtonAction::Raw([0, 0, 0, 0])),
            "Firmware function 00 00"
        );
    }

    #[test]
    fn macro_events() {
        assert_eq!(
            describe_macro_event(&MacroEvent::KeyDown(0x04)),
            "Key down A"
        );
        assert_eq!(
            describe_macro_event(&MacroEvent::KeyUp(0x28)),
            "Key up Enter"
        );
        assert_eq!(
            describe_macro_event(&MacroEvent::ButtonDown(MouseButton::Left)),
            "Left button down"
        );
        assert_eq!(
            describe_macro_event(&MacroEvent::ButtonUp(MouseButton::Middle)),
            "Middle button up"
        );
        assert_eq!(describe_macro_event(&MacroEvent::Delay(50)), "Delay 50 ms");
    }
}
