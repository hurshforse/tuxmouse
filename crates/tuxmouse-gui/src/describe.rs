//! Human-readable descriptions of button actions and GUI-side validation of a
//! configuration before it is sent to the worker.

use crate::keys;
use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::model::{ButtonAction, DeviceConfig, MacroRepeat, SpecialFunction};

/// One-line description of an action, e.g. "Ctrl + Shift + A".
pub fn action(a: &ButtonAction, cfg: Option<&DeviceConfig>) -> String {
    match a {
        ButtonAction::Mouse(b) => keys::mouse_button_name(*b).to_string(),
        ButtonAction::ScrollUp => "Scroll up".into(),
        ButtonAction::ScrollDown => "Scroll down".into(),
        ButtonAction::MultiClick { button, count, .. } => {
            let what = match count {
                2 => "Double",
                3 => "Triple",
                _ => "Multi",
            };
            format!("{what} {}", keys::mouse_button_name(*button).to_lowercase())
        }
        ButtonAction::FireButton { button, count, .. } => {
            format!(
                "Fire: {} ×{count}",
                keys::mouse_button_name(*button).to_lowercase()
            )
        }
        ButtonAction::Key { modifiers, keys: k } => {
            let parts = keys::combo_parts(*modifiers, *k);
            if parts.is_empty() {
                "Key (none)".into()
            } else {
                parts.join(" + ")
            }
        }
        ButtonAction::FireKey { key, count, .. } => {
            format!("Fire: {} ×{count}", keys::hid_name(*key))
        }
        ButtonAction::Media(m) => keys::media_name(*m).to_string(),
        ButtonAction::Special(s) => special(*s),
        ButtonAction::Macro { slot, repeat } => {
            let name = cfg
                .and_then(|c| c.macros.get(usize::from(*slot)))
                .map(|m| m.name.clone())
                .unwrap_or_else(|| format!("Macro {}", usize::from(*slot) + 1));
            format!("Macro: {name} ({})", repeat_label(*repeat))
        }
        ButtonAction::Disabled => "Disabled".into(),
        ButtonAction::Raw(b) => {
            format!(
                "Unknown function ({:02X} {:02X} {:02X} {:02X})",
                b[0], b[1], b[2], b[3]
            )
        }
    }
}

pub fn special(s: SpecialFunction) -> String {
    match s {
        SpecialFunction::DpiCycle => "DPI cycle".into(),
        SpecialFunction::DpiUp => "DPI +".into(),
        SpecialFunction::DpiDown => "DPI −".into(),
        SpecialFunction::DpiLock(v) => format!("DPI lock {v}"),
        SpecialFunction::LightingToggle => "Lighting on/off".into(),
        SpecialFunction::LightingCycle => "Next lighting effect".into(),
        SpecialFunction::PollingRateCycle => "Polling rate cycle".into(),
    }
}

pub fn repeat_label(r: MacroRepeat) -> String {
    match r {
        MacroRepeat::Times(1) => "once".into(),
        MacroRepeat::Times(n) => format!("{n}×"),
        MacroRepeat::WhileHeld => "while held".into(),
        MacroRepeat::UntilAnyPress => "until next press".into(),
    }
}

/// Validates a configuration (core rules); returns all problems as one message.
pub fn validate(
    cfg: &DeviceConfig,
    model: &ModelInfo,
    macros_known: bool,
    base: Option<&DeviceConfig>,
) -> Result<(), String> {
    tuxmouse_core::validate::validate_against(cfg, model, macros_known, base).map_err(|issues| {
        issues
            .iter()
            .map(|i| i.message.clone())
            .collect::<Vec<_>>()
            .join("\n")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake;

    #[test]
    fn default_config_validates() {
        let cfg = fake::default_config(&fake::M811);
        assert_eq!(validate(&cfg, &fake::M811, true, None), Ok(()));
    }

    #[test]
    fn rejects_missing_left_click() {
        let mut cfg = fake::default_config(&fake::M811);
        cfg.buttons[0] = ButtonAction::Disabled;
        assert!(validate(&cfg, &fake::M811, true, None).is_err());
    }

    #[test]
    fn rejects_bad_dpi() {
        let mut cfg = fake::default_config(&fake::M811);
        cfg.dpi.stages[0].x = 1234;
        assert!(validate(&cfg, &fake::M811, true, None).is_err());
    }

    #[test]
    fn describes_the_last_macro_slot() {
        let a = ButtonAction::Macro {
            slot: u8::MAX,
            repeat: MacroRepeat::Times(1),
        };
        assert_eq!(action(&a, None), "Macro: Macro 256 (once)");
    }

    #[test]
    fn describes_actions() {
        let a = ButtonAction::Key {
            modifiers: tuxmouse_core::model::Modifiers(1),
            keys: [0x04, 0],
        };
        assert_eq!(action(&a, None), "Ctrl + A");
        assert_eq!(
            action(&ButtonAction::Raw([0x50, 6, 0, 0]), None),
            "Unknown function (50 06 00 00)"
        );
    }
}
