//! Parsers for the human-friendly command-line specs (buttons, actions, effects, ...).

use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::keys::{HID_KEYS, MEDIA_KEYS, media_label};
use tuxmouse_core::model::{
    ButtonAction, LightingEffect, MacroRepeat, MediaKey, Modifiers, MouseButton, PollingRate, Rgb,
    SpecialFunction,
};

/// Lower-case alphanumerics only ("Left button" -> "leftbutton").
fn compact(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

// ---------------------------------------------------------------------------
// Polling rate / colours / effects
// ---------------------------------------------------------------------------

pub fn parse_polling(s: &str) -> Result<PollingRate, String> {
    let digits = s.trim().to_lowercase();
    let digits = digits.trim_end_matches("hz").trim();
    let hz: u32 = digits
        .parse()
        .map_err(|_| format!("'{s}' is not a polling rate (use 125, 250, 500 or 1000)"))?;
    PollingRate::ALL
        .into_iter()
        .find(|p| p.hz() == hz)
        .ok_or_else(|| format!("{hz} Hz is not a valid polling rate (use 125, 250, 500 or 1000)"))
}

/// `#rrggbb`, or a colour name (red, green, blue, yellow, cyan, orange, magenta).
pub fn parse_color(s: &str) -> Result<Rgb, String> {
    Rgb::from_name(s)
        .or_else(|| Rgb::from_hex(s.trim()))
        .ok_or_else(|| format!("'{s}' is not a colour (use #rrggbb or a name such as red)"))
}

pub fn parse_dpi_list(s: &str) -> Result<Vec<u32>, String> {
    let mut out = Vec::new();
    for part in s.split(',') {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        out.push(
            p.parse::<u32>()
                .map_err(|_| format!("'{p}' is not a DPI value (example: 800,1600,3200)"))?,
        );
    }
    if out.is_empty() {
        return Err("no DPI stages given (example: --stages 800,1600,3200)".into());
    }
    Ok(out)
}

/// Names of the effects the model offers.
pub fn effect_names(model: &ModelInfo) -> String {
    model
        .effects
        .iter()
        .map(|c| compact(c.effect.label()))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn parse_effect(s: &str, model: &ModelInfo) -> Result<LightingEffect, String> {
    let e = parse_effect_any(s, model)?;
    if model.effect_caps(e).is_none() {
        return Err(format!(
            "the {} effect is not supported by {}. Available: {}",
            e.label(),
            model.name,
            effect_names(model)
        ));
    }
    Ok(e)
}

fn parse_effect_any(s: &str, model: &ModelInfo) -> Result<LightingEffect, String> {
    let c = compact(s);
    let alias = match c.as_str() {
        "streaming" | "rainbow" | "colorful" => Some(LightingEffect::ColorfulStreaming),
        "static" | "solid" => Some(LightingEffect::Steady),
        "breathe" => Some(LightingEffect::Breathing),
        "tail" => Some(LightingEffect::ColorfulTail),
        "stars" | "twinkle" => Some(LightingEffect::StarsTwinkle),
        "none" | "disabled" => Some(LightingEffect::Off),
        _ => None,
    };
    if let Some(a) = alias {
        return Ok(a);
    }
    LightingEffect::ALL
        .into_iter()
        .find(|e| compact(e.label()) == c)
        .ok_or_else(|| {
            format!(
                "unknown lighting effect '{s}'. Available: {}",
                effect_names(model)
            )
        })
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

/// Resolves a 1-based slot number or a (partial) button name to a 0-based index.
pub fn parse_slot(s: &str, model: &ModelInfo) -> Result<usize, String> {
    let n = model.buttons.len();
    // The mode switch occupies a slot but cannot be reassigned.
    let assignable = |i: usize| {
        if model.buttons[i].assignable {
            Ok(i)
        } else {
            Err(format!(
                "button {} is the power/Eco switch under the mouse; it cannot be reassigned",
                i + 1
            ))
        }
    };
    if let Ok(num) = s.trim().parse::<usize>() {
        return if (1..=n).contains(&num) {
            assignable(num - 1)
        } else {
            Err(format!("button number {num} is out of range (1..={n})"))
        };
    }
    // Normalise names: drop the filler words "button"/"key"/"click".
    let norm = |t: &str| -> String {
        let t = t.trim().to_lowercase();
        let suffix = if t.ends_with('+') {
            " plus"
        } else if t.ends_with('-') {
            " minus"
        } else {
            ""
        };
        let t = format!("{t}{suffix}");
        let mut out = String::new();
        for w in t.split(|c: char| !c.is_ascii_alphanumeric()) {
            if w.is_empty() || matches!(w, "button" | "key" | "click") {
                continue;
            }
            out.push_str(w);
        }
        out
    };
    let mut want = norm(s);
    want = match want.as_str() {
        "middle" | "wheel" | "scroll" => "wheel".into(),
        "dpiup" | "dpiplus" => "dpiplus".into(),
        "dpidown" | "dpiminus" => "dpiminus".into(),
        // Former name of the mode-switch slot.
        "top" | "toprear" => "mode".into(),
        other => other.to_string(),
    };
    if want.is_empty() {
        return Err(format!("'{s}' is not a button; {}", slot_help(model)));
    }
    let names: Vec<String> = model.buttons.iter().map(|b| norm(b.name)).collect();
    let matches: Vec<usize> = if let Some(i) = names.iter().position(|nm| *nm == want) {
        vec![i]
    } else {
        (0..n).filter(|i| names[*i].starts_with(&want)).collect()
    };
    match matches.as_slice() {
        [i] => assignable(*i),
        [] => Err(format!("'{s}' is not a button; {}", slot_help(model))),
        many => Err(format!(
            "'{s}' is ambiguous (matches {}); use the button number or a longer name",
            many.iter()
                .map(|i| format!("{} {}", i + 1, model.buttons[*i].name))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn slot_help(model: &ModelInfo) -> String {
    format!(
        "use a number 1..={} (see `tuxmousectl dump`) or a name such as left, right, middle, back, forward, dpi+, dpi-, side3",
        model.buttons.len()
    )
}

pub const ACTION_HELP: &str = "\
Action specs:
  left | right | middle | back | forward     mouse button
  scrollup | scrolldown                      wheel
  key:ctrl+shift+a  key:f5  key:a+b          keyboard (modifiers: ctrl shift alt super, l/r prefix optional;
                                             keypad plus is keypadplus)
  media:volup|voldown|mute|play|stop|prev|next|player|email|calc|computer|home|search|refresh|webstop|webforward|webback|favorites
                                             (player, email, computer, favorites work on Windows only)
  dpi:up | dpi:down | dpi:cycle | dpi:lock:<dpi>
  light:toggle | light:cycle | polling:cycle
  macro:<n>[:once|:held|:until|:<k>x]        run onboard macro n (1-based)
  multiclick:<button>:<count>[:<interval_ms>]
  fire:<button>:<count>[:<interval_ms>]
  firekey:<key>:<count>[:<interval_ms>]
  raw:50:06[:00:00]                          raw firmware code (hex bytes)
  disable";

fn mouse_button(s: &str) -> Option<MouseButton> {
    match compact(s).as_str() {
        "left" | "lmb" | "primary" => Some(MouseButton::Left),
        "right" | "rmb" | "secondary" => Some(MouseButton::Right),
        "middle" | "wheel" | "mmb" => Some(MouseButton::Middle),
        "back" => Some(MouseButton::Back),
        "forward" | "fwd" => Some(MouseButton::Forward),
        _ => None,
    }
}

fn modifier_bit(s: &str) -> Option<u8> {
    Some(match compact(s).as_str() {
        "ctrl" | "control" | "lctrl" | "leftctrl" => Modifiers::LCTRL,
        "shift" | "lshift" | "leftshift" => Modifiers::LSHIFT,
        "alt" | "lalt" | "leftalt" => Modifiers::LALT,
        "super" | "win" | "meta" | "gui" | "cmd" | "lsuper" | "lwin" | "leftsuper" => {
            Modifiers::LSUPER
        }
        "rctrl" | "rightctrl" => Modifiers::RCTRL,
        "rshift" | "rightshift" => Modifiers::RSHIFT,
        "ralt" | "altgr" | "rightalt" => Modifiers::RALT,
        "rsuper" | "rwin" | "rightsuper" => Modifiers::RSUPER,
        _ => return None,
    })
}

/// HID keyboard usage from a key name ("a", "f5", "esc", "page up", "0x2c").
pub fn parse_key(s: &str) -> Result<u8, String> {
    let t = s.trim();
    if let Some(h) = t.strip_prefix("0x") {
        return u8::from_str_radix(h, 16)
            .ok()
            .filter(|u| *u != 0)
            .ok_or_else(|| format!("'{s}' is not a HID usage"));
    }
    let alias = match compact(t).as_str() {
        "esc" | "escape" => Some(0x29),
        "enter" | "return" => Some(0x28),
        "space" | "spacebar" => Some(0x2C),
        "bksp" | "backspace" => Some(0x2A),
        "del" | "delete" => Some(0x4C),
        "ins" | "insert" => Some(0x49),
        "pgup" | "pageup" => Some(0x4B),
        "pgdn" | "pagedown" => Some(0x4E),
        "printscreen" | "prtsc" => Some(0x46),
        "caps" | "capslock" => Some(0x39),
        "menu" | "application" => Some(0x65),
        // '+' separates keys in a combination, so the keypad operators need words.
        "keypaddivide" | "keypadslash" => Some(0x54),
        "keypadmultiply" | "keypadstar" => Some(0x55),
        "keypadminus" => Some(0x56),
        "keypadplus" => Some(0x57),
        _ => None,
    };
    if let Some(a) = alias {
        return Ok(a);
    }
    let is_mod = |u: u8| (0xE0..=0xE7).contains(&u);
    let keys = || HID_KEYS.iter().filter(|(u, _)| !is_mod(*u));
    // Symbols matter here ("Keypad -" is not "Keypad /"); case and spaces do not.
    let squash = |n: &str| -> String {
        n.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    };
    let exact = squash(t);
    if let Some((u, _)) = keys().find(|(_, n)| squash(n) == exact) {
        return Ok(*u);
    }
    let c = compact(t);
    if !c.is_empty() {
        let matches: Vec<&(u8, &str)> = keys().filter(|(_, n)| compact(n) == c).collect();
        match matches.as_slice() {
            [(u, _)] => return Ok(*u),
            [] => {}
            many => {
                return Err(format!(
                    "'{s}' is ambiguous (matches {})",
                    many.iter().map(|(_, n)| *n).collect::<Vec<_>>().join(", ")
                ));
            }
        }
    }
    Err(format!(
        "unknown key '{s}' (examples: a, 5, f5, esc, enter, space, pageup)"
    ))
}

fn parse_media(s: &str) -> Result<MediaKey, String> {
    let c = compact(s);
    let alias = match c.as_str() {
        "volup" | "volumeup" => Some(MediaKey::VolumeUp),
        "voldown" | "volumedown" => Some(MediaKey::VolumeDown),
        "play" | "pause" | "playpause" => Some(MediaKey::PlayPause),
        "prev" | "previous" | "previoustrack" => Some(MediaKey::Previous),
        "next" | "nexttrack" => Some(MediaKey::Next),
        "player" | "mediaplayer" => Some(MediaKey::MediaPlayer),
        "calc" | "calculator" => Some(MediaKey::Calculator),
        "computer" | "mycomputer" => Some(MediaKey::MyComputer),
        "home" | "webhome" => Some(MediaKey::WebHome),
        "search" | "websearch" => Some(MediaKey::WebSearch),
        "refresh" | "webrefresh" => Some(MediaKey::WebRefresh),
        "webfwd" | "webforward" => Some(MediaKey::WebForward),
        "webback" => Some(MediaKey::WebBack),
        "favorites" | "favourites" | "webfavorites" => Some(MediaKey::WebFavorites),
        "mail" | "email" => Some(MediaKey::Email),
        _ => None,
    };
    if let Some(a) = alias {
        return Ok(a);
    }
    MEDIA_KEYS
        .into_iter()
        .find(|k| compact(media_label(*k)) == c)
        .ok_or_else(|| format!("unknown media key '{s}'"))
}

fn parse_u8(s: &str, what: &str) -> Result<u8, String> {
    s.trim()
        .parse::<u8>()
        .map_err(|_| format!("{what} must be a number 0..=255, got '{s}'"))
}

fn button_arg(s: &str) -> Result<MouseButton, String> {
    mouse_button(s)
        .ok_or_else(|| format!("'{s}' is not a mouse button (left, right, middle, back, forward)"))
}

/// Parses an action spec such as `left`, `key:ctrl+shift+a` or `media:volup`.
pub fn parse_action(spec: &str) -> Result<ButtonAction, String> {
    let spec = spec.trim();
    let (head, rest) = match spec.split_once(':') {
        Some((h, r)) => (h.to_lowercase(), Some(r)),
        None => (spec.to_lowercase(), None),
    };
    let rest_parts: Vec<&str> = rest.map(|r| r.split(':').collect()).unwrap_or_default();
    let need = |what: &str| -> Result<&str, String> {
        rest_parts
            .first()
            .copied()
            .filter(|p| !p.is_empty())
            .ok_or_else(|| format!("'{head}:' needs {what}"))
    };
    // Refuse extra fields instead of silently ignoring them.
    let max_parts = match head.as_str() {
        "mouse" | "key" | "media" | "light" | "lighting" | "polling" => 1,
        "dpi" => match rest_parts.first().map(|p| compact(p)).as_deref() {
            Some("lock" | "sniper") => 2,
            _ => 1,
        },
        "macro" => 2,
        "multiclick" | "fire" | "firekey" => 3,
        // `raw` checks its own length; other heads take no fields.
        _ => usize::MAX,
    };
    if rest_parts.len() > max_parts {
        return Err(format!("too many ':' fields in '{spec}'"));
    }
    match head.as_str() {
        "disable" | "disabled" | "none" | "off" if rest.is_none() => Ok(ButtonAction::Disabled),
        "scrollup" | "wheelup" if rest.is_none() => Ok(ButtonAction::ScrollUp),
        "scrolldown" | "wheeldown" if rest.is_none() => Ok(ButtonAction::ScrollDown),
        "mouse" => Ok(ButtonAction::Mouse(button_arg(need("a mouse button")?)?)),
        "key" => {
            let combo = need("a key combination, e.g. key:ctrl+shift+a")?;
            let mut mods = 0u8;
            let mut keys: Vec<u8> = Vec::new();
            if combo.split('+').any(|t| t.trim().is_empty()) {
                return Err(format!(
                    "empty key in '{combo}': '+' separates keys (the keypad plus key is keypadplus)"
                ));
            }
            for tok in combo.split('+') {
                if let Some(bit) = modifier_bit(tok) {
                    mods |= bit;
                } else {
                    keys.push(parse_key(tok)?);
                }
            }
            if keys.len() > 2 {
                return Err("at most two non-modifier keys are supported".into());
            }
            Ok(tuxmouse_core::keys::key_binding(
                Modifiers(mods),
                [
                    keys.first().copied().unwrap_or(0),
                    keys.get(1).copied().unwrap_or(0),
                ],
            ))
        }
        "media" => Ok(ButtonAction::Media(parse_media(need("a media key")?)?)),
        "dpi" => match compact(need("up, down, cycle or lock:<dpi>")?).as_str() {
            "up" | "plus" => Ok(ButtonAction::Special(SpecialFunction::DpiUp)),
            "down" | "minus" => Ok(ButtonAction::Special(SpecialFunction::DpiDown)),
            "cycle" => Ok(ButtonAction::Special(SpecialFunction::DpiCycle)),
            "lock" | "sniper" => {
                let v = rest_parts
                    .get(1)
                    .ok_or("dpi:lock needs a value, e.g. dpi:lock:800")?;
                let v: u32 = v
                    .trim()
                    .parse()
                    .map_err(|_| format!("'{v}' is not a DPI value"))?;
                Ok(ButtonAction::Special(SpecialFunction::DpiLock(v)))
            }
            other => {
                if let Some(v) = other.strip_prefix("lock").and_then(|v| v.parse().ok()) {
                    Ok(ButtonAction::Special(SpecialFunction::DpiLock(v)))
                } else {
                    Err(format!(
                        "unknown dpi action '{other}' (up, down, cycle, lock:<dpi>)"
                    ))
                }
            }
        },
        "light" | "lighting" => match compact(need("toggle or cycle")?).as_str() {
            "toggle" => Ok(ButtonAction::Special(SpecialFunction::LightingToggle)),
            "cycle" => Ok(ButtonAction::Special(SpecialFunction::LightingCycle)),
            o => Err(format!("unknown lighting action '{o}' (toggle, cycle)")),
        },
        "polling" if compact(need("cycle")?) == "cycle" => {
            Ok(ButtonAction::Special(SpecialFunction::PollingRateCycle))
        }
        "macro" => {
            let n: u8 = need("a macro number")?
                .trim()
                .parse()
                .ok()
                .filter(|n| *n >= 1)
                .ok_or("macro number must be 1 or more")?;
            let repeat = match rest_parts.get(1).map(|s| s.trim().to_lowercase()) {
                None => MacroRepeat::Times(1),
                Some(r) => match r.as_str() {
                    "once" => MacroRepeat::Times(1),
                    "held" | "hold" | "while" => MacroRepeat::WhileHeld,
                    "until" | "toggle" => MacroRepeat::UntilAnyPress,
                    t => {
                        let k = t
                            .trim_end_matches('x')
                            .parse::<u8>()
                            .ok()
                            .filter(|k| *k >= 1)
                            .ok_or_else(|| {
                                format!("unknown macro repeat '{t}' (once, held, until, <k>x)")
                            })?;
                        MacroRepeat::Times(k)
                    }
                },
            };
            Ok(ButtonAction::Macro {
                slot: n - 1,
                repeat,
            })
        }
        "multiclick" | "fire" | "firekey" => {
            let target = need("a target")?;
            let count = parse_u8(
                rest_parts.get(1).ok_or("a click count is required")?,
                "count",
            )?;
            if count == 0 {
                return Err("count must be at least 1".into());
            }
            let (def_interval, is_key) = match head.as_str() {
                "multiclick" => (40, false),
                "fire" => (20, false),
                _ => (25, true),
            };
            let interval_ms = match rest_parts.get(2) {
                Some(i) => parse_u8(i, "interval")?,
                None => def_interval,
            };
            if is_key {
                Ok(ButtonAction::FireKey {
                    key: parse_key(target)?,
                    count,
                    interval_ms,
                })
            } else if head == "multiclick" {
                Ok(ButtonAction::MultiClick {
                    button: button_arg(target)?,
                    count,
                    interval_ms,
                })
            } else {
                Ok(ButtonAction::FireButton {
                    button: button_arg(target)?,
                    count,
                    interval_ms,
                })
            }
        }
        "raw" => {
            let mut b = [0u8; 4];
            if rest_parts.is_empty() || rest_parts.len() > 4 {
                return Err("raw needs 1 to 4 hex bytes, e.g. raw:50:06".into());
            }
            for (i, p) in rest_parts.iter().enumerate() {
                b[i] = u8::from_str_radix(p.trim().trim_start_matches("0x"), 16)
                    .map_err(|_| format!("'{p}' is not a hex byte"))?;
            }
            Ok(ButtonAction::Raw(b))
        }
        _ if rest.is_none() => mouse_button(&head)
            .map(ButtonAction::Mouse)
            .ok_or_else(|| format!("unknown action '{spec}'\n{ACTION_HELP}")),
        _ => Err(format!("unknown action '{spec}'\n{ACTION_HELP}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tuxmouse_hal::drivers::m811::info::M811;

    #[test]
    fn polling() {
        assert_eq!(parse_polling("1000").unwrap(), PollingRate::Hz1000);
        assert_eq!(parse_polling("500Hz").unwrap(), PollingRate::Hz500);
        assert!(parse_polling("2000").is_err());
        assert!(parse_polling("fast").is_err());
    }

    #[test]
    fn effects() {
        let p = |s| parse_effect(s, &M811);
        assert_eq!(p("steady").unwrap(), LightingEffect::Steady);
        assert_eq!(
            p("colorful-streaming").unwrap(),
            LightingEffect::ColorfulStreaming
        );
        assert_eq!(p("Rainbow").unwrap(), LightingEffect::ColorfulStreaming);
        assert_eq!(p("off").unwrap(), LightingEffect::Off);
        assert!(p("disco").is_err());
        // Effects the model does not offer are refused.
        let e = p("wave").unwrap_err();
        assert!(!e.contains("renders nothing"), "{e}");
        assert!(e.contains("not supported") && !e.contains("wave,"), "{e}");
        assert!(p("tail").is_err() && p("stars").is_err());
        assert!(!effect_names(&M811).contains("wave"));
    }

    #[test]
    fn colors() {
        assert_eq!(parse_color("Orange").unwrap(), Rgb::new(255, 128, 0));
        assert_eq!(parse_color("#00ff00").unwrap(), Rgb::new(0, 255, 0));
        assert!(parse_color("pink").is_err());
    }

    #[test]
    fn slots() {
        assert_eq!(parse_slot("1", &M811).unwrap(), 0);
        assert_eq!(parse_slot("16", &M811).unwrap(), 15);
        assert!(parse_slot("0", &M811).is_err());
        assert!(parse_slot("17", &M811).is_err());
        assert_eq!(parse_slot("left", &M811).unwrap(), 0);
        assert_eq!(parse_slot("Right", &M811).unwrap(), 1);
        assert_eq!(parse_slot("middle", &M811).unwrap(), 2);
        assert_eq!(parse_slot("back", &M811).unwrap(), 3);
        assert_eq!(parse_slot("forward", &M811).unwrap(), 4);
        assert_eq!(parse_slot("dpi+", &M811).unwrap(), 5);
        assert_eq!(parse_slot("dpi-", &M811).unwrap(), 6);
        assert_eq!(parse_slot("side3", &M811).unwrap(), 10);
        assert_eq!(parse_slot("side-key-8", &M811).unwrap(), 15);
        for name in [
            "8",
            "toprear",
            "top rear button",
            "mode",
            "Mode switch (underside)",
        ] {
            let e = parse_slot(name, &M811).unwrap_err();
            assert!(
                e.contains("power/Eco switch") && e.contains("cannot be reassigned"),
                "{name}: {e}"
            );
        }
        assert!(parse_slot("dpi", &M811).is_err());
        assert!(parse_slot("side", &M811).is_err());
        assert!(parse_slot("banana", &M811).is_err());
    }

    #[test]
    fn actions() {
        assert_eq!(
            parse_action("left").unwrap(),
            ButtonAction::Mouse(MouseButton::Left)
        );
        assert_eq!(
            parse_action("Back").unwrap(),
            ButtonAction::Mouse(MouseButton::Back)
        );
        assert_eq!(parse_action("disable").unwrap(), ButtonAction::Disabled);
        assert_eq!(
            parse_action("key:ctrl+shift+a").unwrap(),
            ButtonAction::Key {
                modifiers: Modifiers(Modifiers::LCTRL | Modifiers::LSHIFT),
                keys: [0x04, 0]
            }
        );
        assert_eq!(
            parse_action("key:f5").unwrap(),
            ButtonAction::Key {
                modifiers: Modifiers(0),
                keys: [0x3E, 0]
            }
        );
        assert_eq!(
            parse_action("key:rctrl+esc").unwrap(),
            ButtonAction::Key {
                modifiers: Modifiers(Modifiers::RCTRL),
                keys: [0x29, 0]
            }
        );
        assert_eq!(
            parse_action("media:volup").unwrap(),
            ButtonAction::Media(MediaKey::VolumeUp)
        );
        assert_eq!(
            parse_action("media:play").unwrap(),
            ButtonAction::Media(MediaKey::PlayPause)
        );
        assert_eq!(
            parse_action("dpi:up").unwrap(),
            ButtonAction::Special(SpecialFunction::DpiUp)
        );
        assert_eq!(
            parse_action("dpi:lock:800").unwrap(),
            ButtonAction::Special(SpecialFunction::DpiLock(800))
        );
        assert_eq!(
            parse_action("macro:3:held").unwrap(),
            ButtonAction::Macro {
                slot: 2,
                repeat: MacroRepeat::WhileHeld
            }
        );
        assert_eq!(
            parse_action("multiclick:left:2").unwrap(),
            ButtonAction::MultiClick {
                button: MouseButton::Left,
                count: 2,
                interval_ms: 40
            }
        );
        assert_eq!(
            parse_action("raw:50:06").unwrap(),
            ButtonAction::Raw([0x50, 0x06, 0, 0])
        );
    }

    #[test]
    fn bad_actions() {
        for bad in [
            "",
            "key:",
            "key:ctrl+nope",
            "media:xyz",
            "dpi:sideways",
            "macro:0",
            "bogus",
            "key:a+b+c",
            "fire:left:0",
        ] {
            assert!(parse_action(bad).is_err(), "{bad:?} should fail");
        }
    }

    #[test]
    fn every_key_name_parses_to_its_own_usage() {
        for (u, name) in HID_KEYS {
            // "menu" means the Application key (0x65) and "return" means Enter (0x28).
            if (0xE0..=0xE7).contains(u) || matches!(u, 0x76 | 0x9E) {
                continue;
            }
            assert_eq!(parse_key(name), Ok(*u), "{name}");
        }
        assert_eq!(parse_key("menu"), Ok(0x65));
        assert_eq!(parse_key("return"), Ok(0x28));
    }

    #[test]
    fn keypad_symbols() {
        for (name, usage) in [
            ("keypad-", 0x56),
            ("Keypad -", 0x56),
            ("keypad*", 0x55),
            ("keypad/", 0x54),
            ("keypad+", 0x57),
            ("keypadplus", 0x57),
            ("keypad minus", 0x56),
            ("keypadmultiply", 0x55),
            ("keypaddivide", 0x54),
        ] {
            assert_eq!(parse_key(name), Ok(usage), "{name}");
        }
        let e = parse_key("keypad").unwrap_err();
        assert!(e.contains("ambiguous") && e.contains("Keypad -"), "{e}");
    }

    #[test]
    fn empty_combo_tokens_are_errors() {
        for bad in ["key:ctrl++", "key:+a", "key:a+", "key:keypad+", "key:+"] {
            let e = parse_action(bad).unwrap_err();
            assert!(e.contains("keypadplus"), "{bad}: {e}");
        }
    }

    #[test]
    fn extra_fields_are_errors() {
        for bad in [
            "mouse:left:x",
            "key:a:b",
            "media:volup:x",
            "dpi:up:x",
            "dpi:up:",
            "dpi:lock800:x",
            "dpi:lock:800:x",
            "light:toggle:x",
            "polling:cycle:x",
            "macro:1:held:x",
            "multiclick:left:2:40:x",
            "fire:left:3:20:99",
            "firekey:a:3:20:99",
            "raw:50:06:00:00:00",
            "disable:x",
            "left:x",
        ] {
            assert!(parse_action(bad).is_err(), "{bad:?} should fail");
        }
        for good in [
            "mouse:left",
            "dpi:lock:800",
            "dpi:sniper:800",
            "dpi:lock800",
            "macro:1:held",
            "fire:left:3:20",
            "firekey:a:3:20",
            "raw:50:06:00:00",
        ] {
            assert!(parse_action(good).is_ok(), "{good:?} should parse");
        }
    }
}
