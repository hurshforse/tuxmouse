//! Validation of a [`DeviceConfig`] against a [`ModelInfo`]'s limits.

use crate::caps::ModelInfo;
use crate::model::{ButtonAction, DeviceConfig, MouseButton, SpecialFunction};
use std::fmt;

/// One problem found in a configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Dotted path of the offending field, e.g. `dpi.stages[2].x`.
    pub field: String,
    /// Human-readable message.
    pub message: String,
}

impl fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

fn issue(field: impl Into<String>, message: impl Into<String>) -> ValidationIssue {
    ValidationIssue {
        field: field.into(),
        message: message.into(),
    }
}

/// Checks `cfg` against `model`; returns every problem found. Assumes the
/// macro list in `cfg` is authoritative (see [`validate_with`]).
pub fn validate(cfg: &DeviceConfig, model: &ModelInfo) -> Result<(), Vec<ValidationIssue>> {
    validate_with(cfg, model, true)
}

/// Like [`validate`]. `macros_known` is false when the driver did not read the
/// onboard macros (experimental features off): `cfg.macros` is then empty and
/// not meaningful, so macro bindings are not checked against it.
pub fn validate_with(
    cfg: &DeviceConfig,
    model: &ModelInfo,
    macros_known: bool,
) -> Result<(), Vec<ValidationIssue>> {
    validate_against(cfg, model, macros_known, None)
}

/// Like [`validate_with`], with the configuration currently on the device as `base`.
/// A lighting effect the model does not offer (e.g. a mode the mouse's own cycle button
/// selected) is only an error when it differs from the effect in `base`: an unrelated
/// edit must not be blocked by it, and the driver refuses any actual switch to it.
/// Likewise an out-of-range DPI lock is only an error on a button that differs from `base`.
pub fn validate_against(
    cfg: &DeviceConfig,
    model: &ModelInfo,
    macros_known: bool,
    base: Option<&DeviceConfig>,
) -> Result<(), Vec<ValidationIssue>> {
    let mut v = Vec::new();

    // Polling rate.
    if !model.polling_rates.contains(&cfg.polling_rate) {
        v.push(issue(
            "polling_rate",
            format!(
                "{} Hz polling rate is not supported by {}.",
                cfg.polling_rate.hz(),
                model.name
            ),
        ));
    }

    // DPI.
    let lim = &model.dpi;
    let n = cfg.dpi.stages.len();
    if n == 0 || n > lim.max_stages {
        v.push(issue(
            "dpi.stages",
            format!(
                "The number of DPI stages must be between 1 and {} (found {n}).",
                lim.max_stages
            ),
        ));
    }
    if n > 0 && cfg.dpi.current >= n {
        v.push(issue(
            "dpi.current",
            format!(
                "Current DPI stage {} does not exist (only {n} stage(s) configured).",
                cfg.dpi.current.saturating_add(1)
            ),
        ));
    }
    let dpi_msg = |axis: &str, i: usize, val: u32| {
        format!(
            "DPI stage {} {axis} value {val} is invalid: must be {}-{} in steps of {}.",
            i + 1,
            lim.min,
            lim.max,
            lim.step
        )
    };
    for (i, s) in cfg.dpi.stages.iter().enumerate() {
        if !lim.is_valid(s.x) {
            v.push(issue(format!("dpi.stages[{i}].x"), dpi_msg("X", i, s.x)));
        }
        if cfg.dpi.xy_independent && !lim.is_valid(s.y) {
            v.push(issue(format!("dpi.stages[{i}].y"), dpi_msg("Y", i, s.y)));
        }
    }

    // Lighting.
    let unchanged_effect = base.is_some_and(|b| b.lighting.effect == cfg.lighting.effect);
    if model.effect_caps(cfg.lighting.effect).is_none() && !unchanged_effect {
        v.push(issue(
            "lighting.effect",
            format!(
                "Lighting effect \"{}\" is not supported by {}.",
                cfg.lighting.effect.label(),
                model.name
            ),
        ));
    }
    for (effect, p) in &cfg.lighting.params {
        let label = effect.label();
        let Some(caps) = model.effect_caps(*effect) else {
            v.push(issue(
                format!("lighting.params.{label}"),
                format!(
                    "Lighting effect \"{label}\" is not supported by {}.",
                    model.name
                ),
            ));
            continue;
        };
        if caps.speed && p.speed > model.lighting.max_speed {
            v.push(issue(
                format!("lighting.params.{label}.speed"),
                format!(
                    "{label}: speed {} exceeds the maximum of {}.",
                    p.speed, model.lighting.max_speed
                ),
            ));
        }
        if caps.brightness && p.brightness > model.lighting.max_brightness {
            v.push(issue(
                format!("lighting.params.{label}.brightness"),
                format!(
                    "{label}: brightness {} exceeds the maximum of {}.",
                    p.brightness, model.lighting.max_brightness
                ),
            ));
        }
        if p.colors.len() > caps.colors {
            v.push(issue(
                format!("lighting.params.{label}.colors"),
                format!(
                    "{label}: {} colour(s) given but the effect supports at most {}.",
                    p.colors.len(),
                    caps.colors
                ),
            ));
        }
        // Too few colours is refused by the driver only when it has to write the effect:
        // parameters already on the device must not block unrelated edits.
        let (too_few, needs) = if caps.variable_colors {
            (p.colors.is_empty(), "at least 1".to_string())
        } else {
            (p.colors.len() < caps.colors, caps.colors.to_string())
        };
        if caps.colors > 0 && too_few && base.and_then(|b| b.lighting.params.get(effect)) != Some(p)
        {
            v.push(issue(
                format!("lighting.params.{label}.colors"),
                format!(
                    "{label}: {} colour(s) given but the effect needs {needs}.",
                    p.colors.len()
                ),
            ));
        }
    }

    // Buttons.
    if cfg.buttons.len() != model.buttons.len() {
        v.push(issue(
            "buttons",
            format!(
                "Expected {} button assignments but found {}.",
                model.buttons.len(),
                cfg.buttons.len()
            ),
        ));
    }
    // A non-assignable slot is not a button: it cannot supply the left click and
    // whatever it holds is not the user's to fix.
    let assignable = |i: usize| model.buttons.get(i).is_none_or(|b| b.assignable);
    let left = ButtonAction::Mouse(MouseButton::Left);
    if !cfg
        .buttons
        .iter()
        .enumerate()
        .any(|(i, b)| assignable(i) && *b == left)
    {
        v.push(issue(
            "buttons",
            "At least one button must be configured as click!",
        ));
    }
    for (i, b) in cfg.buttons.iter().enumerate() {
        if !assignable(i) {
            continue;
        }
        let name = model.buttons.get(i).map(|b| b.name).unwrap_or("button");
        match b {
            ButtonAction::Macro { slot, repeat } => {
                if macros_known && usize::from(*slot) >= cfg.macros.len() {
                    v.push(issue(
                        format!("buttons[{i}]"),
                        format!(
                            "{name} runs macro {}, but only {} macro(s) exist.",
                            u32::from(*slot) + 1,
                            cfg.macros.len()
                        ),
                    ));
                }
                if *repeat == crate::model::MacroRepeat::Times(0) {
                    v.push(issue(
                        format!("buttons[{i}]"),
                        format!("{name}: macro repeat count must be at least 1."),
                    ));
                }
            }
            ButtonAction::MultiClick { count, .. }
            | ButtonAction::FireButton { count, .. }
            | ButtonAction::FireKey { count, .. }
                if *count == 0 =>
            {
                v.push(issue(
                    format!("buttons[{i}]"),
                    format!("{name}: click/press count must be at least 1."),
                ));
            }
            ButtonAction::Special(SpecialFunction::DpiLock(val))
                if !lim.is_valid(*val) && base.and_then(|x| x.buttons.get(i)) != Some(b) =>
            {
                v.push(issue(
                    format!("buttons[{i}]"),
                    format!(
                        "{name}: DPI lock value {val} is invalid: must be {}-{} in steps of {}.",
                        lim.min, lim.max, lim.step
                    ),
                ));
            }
            _ => {}
        }
    }

    // Macros.
    if cfg.macros.len() > model.max_macros {
        v.push(issue(
            "macros",
            format!(
                "At most {} macros are supported (found {}).",
                model.max_macros,
                cfg.macros.len()
            ),
        ));
    }
    for (i, m) in cfg.macros.iter().enumerate() {
        if m.events.len() > model.max_macro_events {
            v.push(issue(
                format!("macros[{i}].events"),
                format!(
                    "Macro \"{}\" has {} events; the limit is {}.",
                    m.name,
                    m.events.len(),
                    model.max_macro_events
                ),
            ));
        }
    }

    if v.is_empty() { Ok(()) } else { Err(v) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::caps::ButtonInfo;
    use crate::model::*;
    use crate::profile::tests::sample_config;

    fn left() -> ButtonAction {
        ButtonAction::Mouse(MouseButton::Left)
    }
    static BUTTONS: [ButtonInfo; 3] = [
        ButtonInfo {
            name: "Left",
            location: "Top",
            assignable: true,
            default_action: left,
        },
        ButtonInfo {
            name: "Right",
            location: "Top",
            assignable: true,
            default_action: left,
        },
        ButtonInfo {
            name: "Extra",
            location: "Side",
            assignable: true,
            default_action: left,
        },
    ];
    static RATES: [PollingRate; 2] = [PollingRate::Hz125, PollingRate::Hz1000];
    static PRESETS: [Rgb; 2] = [Rgb::new(255, 0, 16), Rgb::new(0, 255, 0)];
    static EFFECTS: [EffectCaps; 2] = [
        EffectCaps {
            effect: LightingEffect::Steady,
            speed: false,
            brightness: true,
            direction: false,
            colors: 1,
            presets: &PRESETS,
            variable_colors: false,
            status: crate::caps::FeatureStatus::HardwareVerified,
        },
        EffectCaps {
            effect: LightingEffect::Breathing,
            speed: true,
            brightness: true,
            direction: false,
            colors: 7,
            presets: &[],
            variable_colors: true,
            status: crate::caps::FeatureStatus::Implemented,
        },
    ];

    fn model() -> ModelInfo {
        ModelInfo {
            id: "test",
            name: "Test Mouse",
            vendor_id: 1,
            products: &[],
            buttons: &BUTTONS,
            dpi: DpiLimits {
                min: 50,
                max: 26000,
                step: 50,
                max_stages: 5,
            },
            polling_rates: &RATES,
            lighting: LightingLimits {
                max_speed: 4,
                max_brightness: 4,
            },
            effects: &EFFECTS,
            max_macros: 2,
            max_macro_events: 4,
            features: &[],
            notes: &[],
        }
    }

    fn good() -> DeviceConfig {
        let mut c = sample_config();
        c.macros.push(Macro {
            name: "b".into(),
            events: vec![],
        });
        c
    }

    fn fields(r: Result<(), Vec<ValidationIssue>>) -> Vec<String> {
        r.unwrap_err().into_iter().map(|i| i.field).collect()
    }

    #[test]
    fn unknown_macros_skip_slot_check() {
        let mut c = good();
        c.buttons[2] = ButtonAction::Macro {
            slot: 0,
            repeat: crate::model::MacroRepeat::Times(1),
        };
        c.macros.clear();
        assert_eq!(fields(validate(&c, &model())), ["buttons[2]"]);
        assert!(validate_with(&c, &model(), false).is_ok());
    }

    #[test]
    fn presets_do_not_restrict_colours() {
        let mut c = good();
        c.lighting
            .params
            .get_mut(&LightingEffect::Steady)
            .unwrap()
            .colors = vec![Rgb::new(1, 2, 3)];
        assert_eq!(validate(&c, &model()), Ok(()));
    }

    #[test]
    fn colour_counts() {
        for (effect, bad, field) in [
            (LightingEffect::Steady, 0, "lighting.params.Steady.colors"),
            (LightingEffect::Steady, 2, "lighting.params.Steady.colors"),
            (
                LightingEffect::Breathing,
                0,
                "lighting.params.Breathing.colors",
            ),
            (
                LightingEffect::Breathing,
                8,
                "lighting.params.Breathing.colors",
            ),
        ] {
            let mut c = good();
            c.lighting.params.entry(effect).or_default().colors = vec![Rgb::new(1, 2, 3); bad];
            assert_eq!(fields(validate(&c, &model())), [field], "{effect:?} {bad}");
        }
        // An empty list already on the device must not block unrelated edits.
        let mut c = good();
        c.lighting
            .params
            .entry(LightingEffect::Breathing)
            .or_default()
            .colors = vec![];
        let base = c.clone();
        c.polling_rate = PollingRate::Hz125;
        assert_eq!(validate_against(&c, &model(), true, Some(&base)), Ok(()));
    }

    #[test]
    fn valid_config_passes() {
        assert_eq!(validate(&good(), &model()), Ok(()));
    }

    #[test]
    fn dpi_checks() {
        let mut c = good();
        c.dpi.stages[0].x = 825;
        let r = validate(&c, &model()).unwrap_err();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].field, "dpi.stages[0].x");
        assert!(
            r[0].message.contains("50-26000") && r[0].message.contains("steps of 50"),
            "{}",
            r[0]
        );

        let mut c = good();
        c.dpi.stages[0].x = 30000;
        assert_eq!(fields(validate(&c, &model())), ["dpi.stages[0].x"]);

        // Y ignored unless independent.
        let mut c = good();
        c.dpi.stages[0].y = 7;
        assert!(validate(&c, &model()).is_ok());
        c.dpi.xy_independent = true;
        assert_eq!(fields(validate(&c, &model())), ["dpi.stages[0].y"]);
    }

    #[test]
    fn stage_count_and_current() {
        let mut c = good();
        c.dpi.stages.clear();
        assert_eq!(fields(validate(&c, &model())), ["dpi.stages"]);
        let mut c = good();
        c.dpi.stages = vec![c.dpi.stages[0]; 6];
        assert_eq!(fields(validate(&c, &model())), ["dpi.stages"]);
        let mut c = good();
        c.dpi.stages = vec![c.dpi.stages[0]; 5];
        assert!(validate(&c, &model()).is_ok());
        c.dpi.current = 5;
        assert_eq!(fields(validate(&c, &model())), ["dpi.current"]);
        c.dpi.current = usize::MAX;
        assert_eq!(fields(validate(&c, &model())), ["dpi.current"]);
    }

    #[test]
    fn polling_rate() {
        let mut c = good();
        c.polling_rate = PollingRate::Hz500;
        assert_eq!(fields(validate(&c, &model())), ["polling_rate"]);
    }

    #[test]
    fn lighting_limits() {
        let mut c = good();
        c.lighting.params.insert(
            LightingEffect::Breathing,
            EffectParams {
                speed: 5,
                brightness: 9,
                reverse: false,
                colors: vec![Rgb::default(); 8],
            },
        );
        let f = fields(validate(&c, &model()));
        assert_eq!(
            f,
            [
                "lighting.params.Breathing.speed",
                "lighting.params.Breathing.brightness",
                "lighting.params.Breathing.colors"
            ]
        );
        // Steady has no speed: a stale speed value is not an error; too many colours is.
        let mut c = good();
        c.lighting
            .params
            .get_mut(&LightingEffect::Steady)
            .unwrap()
            .speed = 200;
        assert!(validate(&c, &model()).is_ok());
        c.lighting
            .params
            .get_mut(&LightingEffect::Steady)
            .unwrap()
            .colors = vec![Rgb::new(0, 255, 0); 2];
        assert_eq!(
            fields(validate(&c, &model())),
            ["lighting.params.Steady.colors"]
        );
    }

    #[test]
    fn unsupported_effect() {
        let mut c = good();
        c.lighting.effect = LightingEffect::Wave;
        assert_eq!(fields(validate(&c, &model())), ["lighting.effect"]);
        let mut c = good();
        c.lighting
            .params
            .insert(LightingEffect::Wave, EffectParams::default());
        assert_eq!(fields(validate(&c, &model())), ["lighting.params.Wave"]);
    }

    #[test]
    fn unsupported_effect_is_tolerated_when_unchanged() {
        let mut c = good();
        c.lighting.effect = LightingEffect::Wave;
        let base = c.clone();
        assert_eq!(validate_against(&c, &model(), true, Some(&base)), Ok(()));
        // Switching to it from a different effect is still an error.
        assert_eq!(
            fields(validate_against(&c, &model(), true, Some(&good()))),
            ["lighting.effect"]
        );
    }

    #[test]
    fn dpi_lock_is_checked_only_when_changed() {
        let lock = |v| ButtonAction::Special(SpecialFunction::DpiLock(v));
        let mut c = good();
        c.buttons[2] = lock(800);
        assert_eq!(validate(&c, &model()), Ok(()));
        for bad in [0, 825, 30000] {
            c.buttons[2] = lock(bad);
            assert_eq!(fields(validate(&c, &model())), ["buttons[2]"]);
            assert_eq!(
                fields(validate_against(&c, &model(), true, Some(&good()))),
                ["buttons[2]"]
            );
            // Already on the device: must not block unrelated edits.
            let base = c.clone();
            assert_eq!(validate_against(&c, &model(), true, Some(&base)), Ok(()));
        }
    }

    #[test]
    fn button_vector_length() {
        let mut c = good();
        c.buttons.pop();
        let r = validate(&c, &model()).unwrap_err();
        assert_eq!(r.len(), 1);
        assert!(r[0].message.contains("Expected 3"));
    }

    #[test]
    fn needs_a_left_click() {
        let mut c = good();
        c.buttons[0] = ButtonAction::Mouse(MouseButton::Right);
        let r = validate(&c, &model()).unwrap_err();
        assert_eq!(r.len(), 1);
        assert_eq!(
            r[0].message,
            "At least one button must be configured as click!"
        );
        c.buttons[2] = left();
        assert!(validate(&c, &model()).is_ok());
    }

    #[test]
    fn macro_references_and_limits() {
        let mut c = good();
        c.buttons[2] = ButtonAction::Macro {
            slot: 2,
            repeat: MacroRepeat::WhileHeld,
        };
        assert_eq!(fields(validate(&c, &model())), ["buttons[2]"]);
        c.buttons[2] = ButtonAction::Macro {
            slot: 1,
            repeat: MacroRepeat::Times(0),
        };
        assert_eq!(fields(validate(&c, &model())), ["buttons[2]"]);
        c.buttons[2] = ButtonAction::Macro {
            slot: 1,
            repeat: MacroRepeat::Times(3),
        };
        assert!(validate(&c, &model()).is_ok());

        let mut c = good();
        c.macros[0].events = vec![MacroEvent::Delay(1); 5];
        assert_eq!(fields(validate(&c, &model())), ["macros[0].events"]);
        let mut c = good();
        c.macros.push(Macro {
            name: "c".into(),
            events: vec![],
        });
        assert_eq!(fields(validate(&c, &model())), ["macros"]);
    }

    #[test]
    fn collects_multiple_issues_and_zero_counts() {
        let mut c = good();
        c.dpi.current = 3;
        c.buttons[1] = ButtonAction::MultiClick {
            button: MouseButton::Left,
            count: 0,
            interval_ms: 10,
        };
        assert_eq!(
            fields(validate(&c, &model())),
            ["dpi.current", "buttons[1]"]
        );
    }

    #[test]
    fn non_assignable_slots_are_left_alone() {
        static FIXED: [ButtonInfo; 3] = [
            ButtonInfo {
                name: "Left",
                location: "Top",
                assignable: true,
                default_action: left,
            },
            ButtonInfo {
                name: "Right",
                location: "Top",
                assignable: true,
                default_action: left,
            },
            ButtonInfo {
                name: "Switch",
                location: "Underside",
                assignable: false,
                default_action: left,
            },
        ];
        let mut m = model();
        m.buttons = &FIXED;
        let raw = ButtonAction::Raw([0x50, 0x06, 0, 0]);
        let device = [left(), left(), raw.clone()];
        let mut buttons = [raw.clone(), ButtonAction::Disabled, left()];
        m.keep_fixed_buttons(&mut buttons, &device);
        assert_eq!(buttons, [raw.clone(), ButtonAction::Disabled, raw]);

        let mut c = sample_config();
        c.buttons = vec![left(), left(), ButtonAction::Disabled];
        assert_eq!(validate(&c, &m), Ok(()));
        // A left click on the switch does not count, and its content is not checked.
        c.buttons = vec![ButtonAction::Disabled, ButtonAction::Disabled, left()];
        assert!(fields(validate(&c, &m)).contains(&"buttons".to_string()));
        c.buttons = vec![
            left(),
            left(),
            ButtonAction::Macro {
                slot: 19,
                repeat: MacroRepeat::Times(0),
            },
        ];
        assert_eq!(validate(&c, &m), Ok(()));
    }
}
