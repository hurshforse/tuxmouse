//! Button assignments as seen by the Buttons page: categories, option lists
//! and a flat, JSON-friendly [`ActionSpec`] that QML edits and sends back.
//! Converting a [`ButtonAction`] to a spec and back is lossless.

use crate::{describe, keys};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::keys::media_linux_support;
use tuxmouse_core::model::{
    ButtonAction, DeviceConfig, MacroRepeat, MediaKey, Modifiers, MouseButton, SpecialFunction,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cat {
    Mouse,
    Keyboard,
    Media,
    Dpi,
    MultiFire,
    Macro,
    Lighting,
    Disabled,
    Raw,
}

impl Cat {
    pub fn id(self) -> &'static str {
        match self {
            Cat::Mouse => "mouse",
            Cat::Keyboard => "keyboard",
            Cat::Media => "media",
            Cat::Dpi => "dpi",
            Cat::MultiFire => "multiFire",
            Cat::Macro => "macro",
            Cat::Lighting => "lighting",
            Cat::Disabled => "disabled",
            Cat::Raw => "raw",
        }
    }

    pub fn from_id(id: &str) -> Option<Cat> {
        CATS.iter()
            .map(|c| c.0)
            .chain([Cat::Raw])
            .find(|c| c.id() == id)
    }
}

/// Selectable categories with their labels (Raw is only shown when present).
pub const CATS: [(Cat, &str); 8] = [
    (Cat::Mouse, "Mouse button"),
    (Cat::Keyboard, "Keyboard shortcut"),
    (Cat::Media, "Multimedia"),
    (Cat::Dpi, "DPI & polling"),
    (Cat::MultiFire, "Multi-click & fire"),
    (Cat::Macro, "Macro"),
    (Cat::Lighting, "Lighting"),
    (Cat::Disabled, "Disabled"),
];

pub fn cat_of(a: &ButtonAction) -> Cat {
    match a {
        ButtonAction::Mouse(_) | ButtonAction::ScrollUp | ButtonAction::ScrollDown => Cat::Mouse,
        ButtonAction::Key { .. } => Cat::Keyboard,
        ButtonAction::Media(_) => Cat::Media,
        ButtonAction::Special(SpecialFunction::LightingToggle | SpecialFunction::LightingCycle) => {
            Cat::Lighting
        }
        ButtonAction::Special(_) => Cat::Dpi,
        ButtonAction::MultiClick { .. }
        | ButtonAction::FireButton { .. }
        | ButtonAction::FireKey { .. } => Cat::MultiFire,
        ButtonAction::Macro { .. } => Cat::Macro,
        ButtonAction::Disabled => Cat::Disabled,
        ButtonAction::Raw(_) => Cat::Raw,
    }
}

pub fn default_for(cat: Cat) -> Option<ButtonAction> {
    Some(match cat {
        Cat::Mouse => ButtonAction::Mouse(MouseButton::Left),
        Cat::Keyboard => ButtonAction::Key {
            modifiers: Modifiers(0),
            keys: [0x04, 0],
        },
        Cat::Media => ButtonAction::Media(MediaKey::PlayPause),
        Cat::Dpi => ButtonAction::Special(SpecialFunction::DpiCycle),
        Cat::MultiFire => ButtonAction::MultiClick {
            button: MouseButton::Left,
            count: 2,
            interval_ms: 50,
        },
        Cat::Macro => ButtonAction::Macro {
            slot: 0,
            repeat: MacroRepeat::Times(1),
        },
        Cat::Lighting => ButtonAction::Special(SpecialFunction::LightingToggle),
        Cat::Disabled => ButtonAction::Disabled,
        Cat::Raw => return None,
    })
}

/// `true` if replacing button `slot` with `new` would leave no left click.
/// `assignable` excludes slots that are not buttons (the mode switch).
pub fn removes_last_left(
    cfg: &DeviceConfig,
    slot: usize,
    new: &ButtonAction,
    assignable: impl Fn(usize) -> bool,
) -> bool {
    let left = ButtonAction::Mouse(MouseButton::Left);
    *new != left
        && cfg.buttons.get(slot) == Some(&left)
        && !cfg
            .buttons
            .iter()
            .enumerate()
            .any(|(i, b)| i != slot && assignable(i) && *b == left)
}

/// Options of the "Button" combo for the Mouse category.
fn mouse_options() -> Vec<ButtonAction> {
    keys::MOUSE_BUTTONS
        .iter()
        .map(|b| ButtonAction::Mouse(*b))
        .chain([ButtonAction::ScrollUp, ButtonAction::ScrollDown])
        .collect()
}

const DPI_LABELS: [&str; 5] = [
    "DPI cycle",
    "DPI +",
    "DPI −",
    "DPI lock (sniper)",
    "Polling rate cycle",
];
const LIGHT_LABELS: [&str; 2] = ["Lighting on/off", "Next lighting effect"];
const MULTI_MODES: [&str; 4] = [
    "Double click",
    "Triple click",
    "Fire button (repeat click)",
    "Fire key (repeat key)",
];
const MULTI_BUTTONS: [(MouseButton, &str); 3] = [
    (MouseButton::Left, "Left"),
    (MouseButton::Right, "Right"),
    (MouseButton::Middle, "Middle"),
];
const REPEAT_MODES: [&str; 4] = [
    "Play once",
    "Play several times",
    "Repeat while held",
    "Repeat until next press",
];

/// Static option lists for the editor combos.
pub fn catalog() -> Value {
    let media: Vec<Value> = keys::media_keys_linux_first()
        .into_iter()
        .map(|k| json!({"label": keys::media_label(k), "linux": media_linux_support(k)}))
        .collect();
    json!({
        "categories": CATS.iter().map(|(c, l)| json!({"id": c.id(), "label": l})).collect::<Vec<_>>(),
        "mouse": mouse_options().iter().map(|a| describe::action(a, None)).collect::<Vec<_>>(),
        "media": media,
        "mediaWindowsOnly": keys::MEDIA_WINDOWS_ONLY,
        "dpi": DPI_LABELS,
        "lighting": LIGHT_LABELS,
        "multiModes": MULTI_MODES,
        "multiButtons": MULTI_BUTTONS.iter().map(|b| b.1).collect::<Vec<_>>(),
        "repeatModes": REPEAT_MODES,
    })
}

/// Flat description of one assignment. Indices refer to the lists of
/// [`catalog`]. Output-only fields are ignored when converting back.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ActionSpec {
    pub cat: String,
    pub mouse: usize,
    pub mods: u8,
    pub keys: [u8; 2],
    pub media: usize,
    pub dpi_fn: usize,
    pub lock_dpi: u32,
    pub light_fn: usize,
    pub multi_mode: usize,
    pub button: usize,
    pub key: u8,
    pub count: u8,
    pub interval: u8,
    pub macro_slot: usize,
    pub repeat_mode: usize,
    pub times: u8,
    pub raw: [u8; 4],
    // ---- output only ----
    pub chips: Vec<String>,
    pub key_name: String,
    pub media_linux: bool,
    pub raw_title: String,
    pub raw_note: String,
    pub description: String,
}

impl Default for ActionSpec {
    fn default() -> Self {
        ActionSpec {
            cat: "disabled".into(),
            mouse: 0,
            mods: 0,
            keys: [0, 0],
            media: 0,
            dpi_fn: 0,
            lock_dpi: 800,
            light_fn: 0,
            multi_mode: 0,
            button: 0,
            key: 0x04,
            count: 3,
            interval: 50,
            macro_slot: 0,
            repeat_mode: 0,
            times: 3,
            raw: [0; 4],
            chips: Vec::new(),
            key_name: String::new(),
            media_linux: true,
            raw_title: String::new(),
            raw_note: String::new(),
            description: String::new(),
        }
    }
}

fn button_index(b: MouseButton) -> usize {
    MULTI_BUTTONS.iter().position(|x| x.0 == b).unwrap_or(0)
}

impl ActionSpec {
    pub fn from_action(a: &ButtonAction, cfg: Option<&DeviceConfig>) -> ActionSpec {
        let mut s = ActionSpec {
            cat: cat_of(a).id().into(),
            description: describe::action(a, cfg),
            ..Default::default()
        };
        match *a {
            ButtonAction::Mouse(_) | ButtonAction::ScrollUp | ButtonAction::ScrollDown => {
                s.mouse = mouse_options().iter().position(|o| o == a).unwrap_or(0);
            }
            ButtonAction::Key { modifiers, keys: k } => {
                s.mods = modifiers.0;
                s.keys = k;
                s.chips = keys::combo_parts(modifiers, k);
            }
            ButtonAction::Media(m) => {
                s.media = keys::media_keys_linux_first()
                    .iter()
                    .position(|k| *k == m)
                    .unwrap_or(0);
                s.media_linux = media_linux_support(m);
            }
            ButtonAction::Special(sf) => match sf {
                SpecialFunction::DpiCycle => s.dpi_fn = 0,
                SpecialFunction::DpiUp => s.dpi_fn = 1,
                SpecialFunction::DpiDown => s.dpi_fn = 2,
                SpecialFunction::DpiLock(v) => {
                    s.dpi_fn = 3;
                    s.lock_dpi = v;
                }
                SpecialFunction::PollingRateCycle => s.dpi_fn = 4,
                SpecialFunction::LightingToggle => s.light_fn = 0,
                SpecialFunction::LightingCycle => s.light_fn = 1,
            },
            ButtonAction::MultiClick {
                button,
                count,
                interval_ms,
            } => {
                s.multi_mode = if count == 3 { 1 } else { 0 };
                s.button = button_index(button);
                s.count = count;
                s.interval = interval_ms;
            }
            ButtonAction::FireButton {
                button,
                count,
                interval_ms,
            } => {
                s.multi_mode = 2;
                s.button = button_index(button);
                s.count = count;
                s.interval = interval_ms;
            }
            ButtonAction::FireKey {
                key,
                count,
                interval_ms,
            } => {
                s.multi_mode = 3;
                s.key = key;
                s.count = count;
                s.interval = interval_ms;
            }
            ButtonAction::Macro { slot, repeat } => {
                s.macro_slot = usize::from(slot);
                match repeat {
                    MacroRepeat::Times(1) => s.repeat_mode = 0,
                    MacroRepeat::Times(n) => {
                        s.repeat_mode = 1;
                        s.times = n;
                    }
                    MacroRepeat::WhileHeld => s.repeat_mode = 2,
                    MacroRepeat::UntilAnyPress => s.repeat_mode = 3,
                }
            }
            ButtonAction::Disabled => {}
            ButtonAction::Raw(b) => {
                s.raw = b;
                let (title, note) = if b[0] == 0x22 {
                    (
                        "Vendor media code",
                        "This media code was written by the vendor software. Linux ignores it, so the key does nothing here. Pick Multimedia and choose a function to rewrite it in the form Linux understands.",
                    )
                } else {
                    (
                        "Unknown function",
                        "This code is not understood yet and is preserved as is. Pick another type to replace it.",
                    )
                };
                s.raw_title = title.into();
                s.raw_note = format!(
                    "Code {:02X} {:02X} {:02X} {:02X}. {note}",
                    b[0], b[1], b[2], b[3]
                );
            }
        }
        s.key_name = keys::hid_name(s.key);
        s
    }

    /// The action this spec describes; `None` for an unknown category.
    pub fn to_action(&self, model: Option<&ModelInfo>) -> Option<ButtonAction> {
        let button = MULTI_BUTTONS.get(self.button).map(|b| b.0)?;
        let count = self.count.max(1);
        let interval_ms = self.interval.max(1);
        Some(match Cat::from_id(&self.cat)? {
            Cat::Mouse => mouse_options().get(self.mouse)?.clone(),
            Cat::Keyboard => tuxmouse_core::keys::key_binding(Modifiers(self.mods), self.keys),
            Cat::Media => ButtonAction::Media(*keys::media_keys_linux_first().get(self.media)?),
            Cat::Dpi => ButtonAction::Special(match self.dpi_fn {
                0 => SpecialFunction::DpiCycle,
                1 => SpecialFunction::DpiUp,
                2 => SpecialFunction::DpiDown,
                3 => SpecialFunction::DpiLock(match model {
                    Some(m) => m.dpi.snap(self.lock_dpi),
                    None => self.lock_dpi,
                }),
                4 => SpecialFunction::PollingRateCycle,
                _ => return None,
            }),
            Cat::Lighting => ButtonAction::Special(match self.light_fn {
                0 => SpecialFunction::LightingToggle,
                1 => SpecialFunction::LightingCycle,
                _ => return None,
            }),
            Cat::MultiFire => match self.multi_mode {
                0 => ButtonAction::MultiClick {
                    button,
                    count: 2,
                    interval_ms,
                },
                1 => ButtonAction::MultiClick {
                    button,
                    count: 3,
                    interval_ms,
                },
                2 => ButtonAction::FireButton {
                    button,
                    count,
                    interval_ms,
                },
                3 => ButtonAction::FireKey {
                    key: self.key,
                    count,
                    interval_ms,
                },
                _ => return None,
            },
            Cat::Macro => ButtonAction::Macro {
                slot: u8::try_from(self.macro_slot).ok()?,
                repeat: match self.repeat_mode {
                    0 => MacroRepeat::Times(1),
                    1 => MacroRepeat::Times(if self.times >= 2 { self.times } else { 3 }),
                    2 => MacroRepeat::WhileHeld,
                    3 => MacroRepeat::UntilAnyPress,
                    _ => return None,
                },
            },
            Cat::Disabled => ButtonAction::Disabled,
            Cat::Raw => ButtonAction::Raw(self.raw),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake;
    use tuxmouse_core::model::Modifiers;

    #[test]
    fn last_left_click_is_protected() {
        let cfg = fake::default_config(&fake::M811);
        let all = |_| true;
        assert!(removes_last_left(&cfg, 0, &ButtonAction::Disabled, all));
        assert!(!removes_last_left(&cfg, 1, &ButtonAction::Disabled, all));
        assert!(!removes_last_left(
            &cfg,
            0,
            &ButtonAction::Mouse(MouseButton::Left),
            all
        ));
        let mut two = cfg.clone();
        two.buttons[3] = ButtonAction::Mouse(MouseButton::Left);
        assert!(!removes_last_left(&two, 0, &ButtonAction::Disabled, all));
        // A left click on the mode switch does not count.
        assert!(removes_last_left(&two, 0, &ButtonAction::Disabled, |i| i != 3));
    }

    #[test]
    fn every_category_has_a_default_of_that_category() {
        for (c, _) in CATS {
            let a = default_for(c).expect("default");
            assert_eq!(cat_of(&a), c);
            assert_eq!(Cat::from_id(c.id()), Some(c));
        }
        assert_eq!(Cat::from_id("raw"), Some(Cat::Raw));
        assert_eq!(Cat::from_id("nope"), None);
    }

    #[test]
    fn specs_round_trip_through_json() {
        let actions = [
            ButtonAction::Mouse(MouseButton::Forward),
            ButtonAction::ScrollDown,
            ButtonAction::Key {
                modifiers: Modifiers(Modifiers::LCTRL | Modifiers::LSHIFT),
                keys: [0x17, 0x04],
            },
            ButtonAction::Media(MediaKey::Mute),
            ButtonAction::Media(MediaKey::Email),
            ButtonAction::Special(SpecialFunction::DpiLock(1200)),
            ButtonAction::Special(SpecialFunction::PollingRateCycle),
            ButtonAction::Special(SpecialFunction::LightingCycle),
            ButtonAction::MultiClick {
                button: MouseButton::Right,
                count: 3,
                interval_ms: 20,
            },
            ButtonAction::FireButton {
                button: MouseButton::Middle,
                count: 7,
                interval_ms: 90,
            },
            ButtonAction::FireKey {
                key: 0x2c,
                count: 4,
                interval_ms: 10,
            },
            ButtonAction::Macro {
                slot: 2,
                repeat: MacroRepeat::Times(5),
            },
            ButtonAction::Macro {
                slot: 0,
                repeat: MacroRepeat::UntilAnyPress,
            },
            ButtonAction::Disabled,
            ButtonAction::Raw([0x50, 0x06, 0, 0]),
        ];
        for a in actions {
            let spec = ActionSpec::from_action(&a, None);
            let text = serde_json::to_string(&spec).unwrap();
            let back: ActionSpec = serde_json::from_str(&text).unwrap();
            assert_eq!(back.to_action(Some(&fake::M811)), Some(a.clone()), "{text}");
        }
    }

    #[test]
    fn partial_specs_from_qml_use_defaults() {
        let s: ActionSpec = serde_json::from_str(r#"{"cat":"multiFire","multiMode":2}"#).unwrap();
        assert_eq!(
            s.to_action(None),
            Some(ButtonAction::FireButton {
                button: MouseButton::Left,
                count: 3,
                interval_ms: 50
            })
        );
        let s: ActionSpec =
            serde_json::from_str(r#"{"cat":"dpi","dpiFn":3,"lockDpi":1234}"#).unwrap();
        assert_eq!(
            s.to_action(Some(&fake::M811)),
            Some(ButtonAction::Special(SpecialFunction::DpiLock(1250)))
        );
        let s: ActionSpec =
            serde_json::from_str(r#"{"cat":"macro","repeatMode":1,"times":1}"#).unwrap();
        assert_eq!(
            s.to_action(None),
            Some(ButtonAction::Macro {
                slot: 0,
                repeat: MacroRepeat::Times(3)
            })
        );
        let s: ActionSpec = serde_json::from_str(r#"{"cat":"bogus"}"#).unwrap();
        assert_eq!(s.to_action(None), None);
    }

    #[test]
    fn spec_describes_keys_and_raw_codes() {
        let s = ActionSpec::from_action(
            &ButtonAction::Key {
                modifiers: Modifiers(1),
                keys: [0x04, 0],
            },
            None,
        );
        assert_eq!(s.chips, vec!["Ctrl", "A"]);
        assert_eq!(s.description, "Ctrl + A");
        let r = ActionSpec::from_action(&ButtonAction::Raw([0x22, 1, 2, 3]), None);
        assert_eq!(r.raw_title, "Vendor media code");
        assert!(r.raw_note.starts_with("Code 22 01 02 03."));
    }
}
