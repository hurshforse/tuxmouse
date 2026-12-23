//! Edits of the working configuration made by the pages (Qt-free). Each
//! returns `true` when the configuration changed.

use crate::macro_edit;
use crate::settings::unique_name;
use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::model::{
    DeviceConfig, DpiStage, EffectParams, LightingEffect, Macro, MacroEvent, MouseButton,
    PollingRate, Rgb,
};

/// Default colours for newly added stages.
pub const NEW_COLORS: [Rgb; 8] = [
    Rgb::new(255, 0, 0),
    Rgb::new(0, 0, 255),
    Rgb::new(0, 255, 0),
    Rgb::new(255, 255, 0),
    Rgb::new(255, 0, 255),
    Rgb::new(0, 255, 255),
    Rgb::new(255, 128, 0),
    Rgb::new(255, 255, 255),
];

fn set<T: PartialEq>(slot: &mut T, v: T) -> bool {
    if *slot == v {
        false
    } else {
        *slot = v;
        true
    }
}

// ---------------------------------------------------------------------------
// Performance
// ---------------------------------------------------------------------------

/// Sets a stage's DPI (`axis` 0 = X, also Y unless X/Y are independent; 1 = Y).
pub fn set_stage_dpi(c: &mut DeviceConfig, m: &ModelInfo, i: usize, axis: u8, v: u32) -> bool {
    let v = m.dpi.snap(v);
    let xy = c.dpi.xy_independent;
    let Some(s) = c.dpi.stages.get_mut(i) else {
        return false;
    };
    match axis {
        0 if xy => set(&mut s.x, v),
        0 => set(&mut s.x, v) | set(&mut s.y, v),
        _ if xy => set(&mut s.y, v),
        _ => false,
    }
}

pub fn set_stage_color(c: &mut DeviceConfig, i: usize, rgb: Rgb) -> bool {
    c.dpi
        .stages
        .get_mut(i)
        .is_some_and(|s| set(&mut s.color, rgb))
}

pub fn set_current_stage(c: &mut DeviceConfig, i: usize) -> bool {
    i < c.dpi.stages.len() && set(&mut c.dpi.current, i)
}

pub fn add_stage(c: &mut DeviceConfig, m: &ModelInfo) -> bool {
    if c.dpi.stages.len() >= m.dpi.max_stages {
        return false;
    }
    let last = c.dpi.stages.last().map(|s| s.x).unwrap_or(800);
    let x = m.dpi.snap(last.saturating_add(400));
    let color = NEW_COLORS[c.dpi.stages.len() % NEW_COLORS.len()];
    c.dpi.stages.push(DpiStage { x, y: x, color });
    true
}

pub fn remove_stage(c: &mut DeviceConfig, i: usize) -> bool {
    if c.dpi.stages.len() <= 1 || i >= c.dpi.stages.len() {
        return false;
    }
    c.dpi.stages.remove(i);
    if c.dpi.current > i || c.dpi.current >= c.dpi.stages.len() {
        c.dpi.current = c.dpi.current.saturating_sub(1);
    }
    true
}

pub fn set_xy_independent(c: &mut DeviceConfig, on: bool) -> bool {
    if !set(&mut c.dpi.xy_independent, on) {
        return false;
    }
    if !on {
        for s in &mut c.dpi.stages {
            s.y = s.x;
        }
    }
    true
}

pub fn set_polling_rate(c: &mut DeviceConfig, m: &ModelInfo, hz: u32) -> bool {
    match PollingRate::ALL
        .into_iter()
        .find(|r| r.hz() == hz && m.polling_rates.contains(r))
    {
        Some(r) => set(&mut c.polling_rate, r),
        None => false,
    }
}

// ---------------------------------------------------------------------------
// Lighting
// ---------------------------------------------------------------------------

/// Parses an effect id as produced by serde ("ColorfulStreaming").
pub fn effect_from_id(id: &str) -> Option<LightingEffect> {
    serde_json::from_value(serde_json::Value::String(id.to_string())).ok()
}

pub fn effect_id(e: LightingEffect) -> String {
    serde_json::to_value(e)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

pub fn set_effect(c: &mut DeviceConfig, m: &ModelInfo, e: LightingEffect) -> bool {
    m.effect_caps(e).is_some() && set(&mut c.lighting.effect, e)
}

fn params(c: &mut DeviceConfig) -> &mut EffectParams {
    let e = c.lighting.effect;
    c.lighting.params.entry(e).or_default()
}

/// Sets "speed", "brightness" or "reverse" (0/1) of the active effect.
pub fn set_effect_param(c: &mut DeviceConfig, m: &ModelInfo, name: &str, v: i32) -> bool {
    let lim = m.lighting;
    let level = |max: u8| u8::try_from(v.clamp(0, i32::from(max))).unwrap_or(0);
    match name {
        "speed" => set(&mut params(c).speed, level(lim.max_speed)),
        "brightness" => set(&mut params(c).brightness, level(lim.max_brightness)),
        "reverse" => set(&mut params(c).reverse, v != 0),
        _ => false,
    }
}

/// Sets colour `i` of the active effect (grows the list with white, up to the model's limit).
pub fn set_effect_color(c: &mut DeviceConfig, m: &ModelInfo, i: usize, rgb: Rgb) -> bool {
    if m.effect_caps(c.lighting.effect)
        .is_none_or(|caps| i >= caps.colors)
    {
        return false;
    }
    let p = params(c);
    if p.colors.len() <= i {
        p.colors.resize(i + 1, Rgb::new(255, 255, 255));
    }
    set(&mut p.colors[i], rgb)
}

/// Appends a colour not yet in the list (effects with a variable number of colours).
pub fn add_effect_color(c: &mut DeviceConfig, m: &ModelInfo) -> bool {
    let e = c.lighting.effect;
    let Some(caps) = m.effect_caps(e).filter(|caps| caps.variable_colors) else {
        return false;
    };
    let have = c.lighting.params.get(&e).map_or(&[][..], |p| &p.colors);
    if have.len() >= caps.colors {
        return false;
    }
    let color = NEW_COLORS
        .into_iter()
        .find(|n| !have.contains(n))
        .unwrap_or(NEW_COLORS[have.len() % NEW_COLORS.len()]);
    params(c).colors.push(color);
    true
}

/// Removes colour `i`; the last one stays.
pub fn remove_effect_color(c: &mut DeviceConfig, m: &ModelInfo, i: usize) -> bool {
    let e = c.lighting.effect;
    let removable = m.effect_caps(e).is_some_and(|caps| caps.variable_colors)
        && c.lighting
            .params
            .get(&e)
            .is_some_and(|p| p.colors.len() > 1 && i < p.colors.len());
    if removable {
        params(c).colors.remove(i);
    }
    removable
}

// ---------------------------------------------------------------------------
// Macros
// ---------------------------------------------------------------------------

/// Adds an empty macro; returns its index, or `None` when the mouse is full.
pub fn add_macro(c: &mut DeviceConfig, m: &ModelInfo) -> Option<usize> {
    if c.macros.len() >= m.max_macros {
        return None;
    }
    let names: Vec<String> = c.macros.iter().map(|m| m.name.clone()).collect();
    c.macros.push(Macro {
        name: unique_name("Macro", &names),
        events: Vec::new(),
    });
    Some(c.macros.len() - 1)
}

pub fn rename_macro(c: &mut DeviceConfig, i: usize, name: &str) -> bool {
    c.macros
        .get_mut(i)
        .is_some_and(|m| set(&mut m.name, name.to_string()))
}

pub fn delete_macro(c: &mut DeviceConfig, i: usize) -> bool {
    let ok = i < c.macros.len();
    macro_edit::delete_macro(c, i);
    ok
}

/// Event list operations: 0 = move up, 1 = move down, 2 = remove.
pub fn macro_event_op(c: &mut DeviceConfig, mi: usize, ei: usize, op: u8) -> bool {
    let Some(m) = c.macros.get_mut(mi) else {
        return false;
    };
    match op {
        0 if ei > 0 && ei < m.events.len() => m.events.swap(ei, ei - 1),
        1 if ei + 1 < m.events.len() => m.events.swap(ei, ei + 1),
        2 if ei < m.events.len() => {
            m.events.remove(ei);
        }
        _ => return false,
    }
    true
}

pub fn set_macro_delay(c: &mut DeviceConfig, mi: usize, ei: usize, ms: u32) -> bool {
    let ms = ms.clamp(1, macro_edit::MAX_DELAY_MS);
    match c.macros.get_mut(mi).and_then(|m| m.events.get_mut(ei)) {
        Some(MacroEvent::Delay(d)) => set(d, ms),
        _ => false,
    }
}

/// A click of `button` as macro events (press, 30 ms, release).
pub fn click_events(button: MouseButton) -> Vec<MacroEvent> {
    vec![
        MacroEvent::ButtonDown(button),
        MacroEvent::Delay(30),
        MacroEvent::ButtonUp(button),
    ]
}

/// Appends events to macro `mi`; errors are user-facing messages.
pub fn append_macro_events(
    c: &mut DeviceConfig,
    m: &ModelInfo,
    mi: usize,
    evs: Vec<MacroEvent>,
) -> Result<bool, String> {
    let Some(mac) = c.macros.get_mut(mi) else {
        return Ok(false);
    };
    macro_edit::append_events(&mut mac.events, evs, m.max_macro_events).map(|()| true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake;

    fn cfg() -> DeviceConfig {
        fake::default_config(&fake::M811)
    }

    #[test]
    fn removing_stages_keeps_current_valid() {
        let mut c = cfg();
        c.dpi.current = 4;
        assert!(remove_stage(&mut c, 4));
        assert_eq!(c.dpi.current, 3);
        c.dpi.current = 2;
        assert!(remove_stage(&mut c, 0));
        assert_eq!(c.dpi.current, 1, "follows its stage");
        c.dpi.current = 0;
        assert!(remove_stage(&mut c, 1));
        assert_eq!(c.dpi.current, 0);
        while c.dpi.stages.len() > 1 {
            assert!(remove_stage(&mut c, 0));
        }
        assert!(!remove_stage(&mut c, 0), "last stage stays");
    }

    #[test]
    fn adding_stages_respects_limits() {
        let mut c = cfg();
        let n = c.dpi.stages.len();
        assert!(add_stage(&mut c, &fake::M811));
        assert_eq!(c.dpi.stages.len(), n + 1);
        assert_eq!(c.dpi.stages[n].x, 26000, "snapped to max");
        while c.dpi.stages.len() < 8 {
            assert!(add_stage(&mut c, &fake::M811));
        }
        assert!(!add_stage(&mut c, &fake::M811));
    }

    #[test]
    fn dpi_edits_follow_xy_mode() {
        let mut c = cfg();
        assert!(set_stage_dpi(&mut c, &fake::M811, 0, 0, 1234));
        assert_eq!((c.dpi.stages[0].x, c.dpi.stages[0].y), (1250, 1250));
        assert!(!set_stage_dpi(&mut c, &fake::M811, 0, 1, 500), "Y locked");
        assert!(set_xy_independent(&mut c, true));
        assert!(set_stage_dpi(&mut c, &fake::M811, 0, 1, 500));
        assert_eq!((c.dpi.stages[0].x, c.dpi.stages[0].y), (1250, 500));
        assert!(set_xy_independent(&mut c, false));
        assert_eq!(c.dpi.stages[0].y, 1250, "Y follows X again");
        assert!(!set_stage_dpi(&mut c, &fake::M811, 99, 0, 500));
    }

    #[test]
    fn polling_rate_and_effects() {
        let mut c = cfg();
        assert!(set_polling_rate(&mut c, &fake::M811, 1000));
        assert!(!set_polling_rate(&mut c, &fake::M811, 1000));
        assert!(!set_polling_rate(&mut c, &fake::M811, 333));
        assert_eq!(
            effect_from_id(&effect_id(LightingEffect::ColorfulSteady)),
            Some(LightingEffect::ColorfulSteady)
        );
        assert_eq!(effect_from_id("Nope"), None);
        assert!(set_effect(&mut c, &fake::M811, LightingEffect::Steady));
        assert!(set_effect_param(&mut c, &fake::M811, "speed", 99));
        assert_eq!(c.lighting.params[&LightingEffect::Steady].speed, 4);
        let blue = Rgb::new(0, 0, 255);
        assert!(set_effect_color(&mut c, &fake::M811, 0, blue));
        assert!(!set_effect_color(&mut c, &fake::M811, 0, blue));
        assert!(!set_effect_color(&mut c, &fake::M811, 1, blue), "one only");
        assert_eq!(c.lighting.params[&LightingEffect::Steady].colors, [blue]);
        let before = c.clone();
        assert!(!add_effect_color(&mut c, &fake::M811));
        assert!(!remove_effect_color(&mut c, &fake::M811, 0));
        assert_eq!(c, before);
    }

    #[test]
    fn adding_and_removing_colours_respects_limits() {
        let m = &fake::M811;
        let e = LightingEffect::Breathing;
        let mut c = cfg();
        assert!(set_effect(&mut c, m, e));
        let count = |c: &DeviceConfig| c.lighting.params[&e].colors.len();
        assert_eq!(count(&c), 7);
        assert!(!add_effect_color(&mut c, m), "full");
        assert!(!set_effect_color(&mut c, m, 7, Rgb::new(1, 2, 3)));
        assert!(!remove_effect_color(&mut c, m, 7));
        while count(&c) > 1 {
            assert!(remove_effect_color(&mut c, m, 0));
        }
        assert!(!remove_effect_color(&mut c, m, 0), "last colour stays");
        let only = c.lighting.params[&e].colors[0];
        assert!(add_effect_color(&mut c, m));
        assert_eq!(count(&c), 2);
        assert_ne!(c.lighting.params[&e].colors[1], only);
        while add_effect_color(&mut c, m) {}
        assert_eq!(count(&c), 7);
    }

    #[test]
    fn macro_operations() {
        let mut c = cfg();
        let i = add_macro(&mut c, &fake::M811).unwrap();
        assert_eq!(c.macros[i].name, "Macro");
        assert_eq!(add_macro(&mut c, &fake::M811), Some(1));
        assert_eq!(c.macros[1].name, "Macro (2)");
        assert!(append_macro_events(&mut c, &fake::M811, 0, vec![MacroEvent::Delay(5)]).is_err());
        assert_eq!(
            append_macro_events(&mut c, &fake::M811, 0, click_events(MouseButton::Left)),
            Ok(true)
        );
        assert!(set_macro_delay(&mut c, 0, 1, 9999));
        assert_eq!(c.macros[0].events[1], MacroEvent::Delay(4095));
        assert!(macro_event_op(&mut c, 0, 0, 1));
        assert_eq!(
            c.macros[0].events[1],
            MacroEvent::ButtonDown(MouseButton::Left)
        );
        assert!(!macro_event_op(&mut c, 0, 0, 0));
        assert!(macro_event_op(&mut c, 0, 2, 2));
        assert_eq!(c.macros[0].events.len(), 2);
        assert!(rename_macro(&mut c, 0, "Hi"));
        assert!(delete_macro(&mut c, 0));
        assert!(!delete_macro(&mut c, 5));
    }
}
