//! JSON snapshots of the state for QML (Qt-free). QML parses them with
//! `JSON.parse` whenever the matching change signal fires; all strings are
//! ready to display.

use crate::action::{self, ActionSpec};
use crate::edits::effect_id;
use crate::led;
use crate::macro_edit;
use crate::mouse_geom;
use crate::state::{Link, State};
use serde_json::{Value, json};
use tuxmouse_core::caps::{Feature, FeatureStatus, ModelInfo};
use tuxmouse_core::model::{ConnectionMode, DeviceConfig, LightingEffect, MacroEvent, Rgb};

pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
}

/// Parses `#rrggbb` (QML colour strings may carry an alpha: `#aarrggbb`).
pub fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    let s = if s.len() == 8 { s.get(2..)? } else { s };
    Rgb::from_hex(s).or_else(|| Rgb::from_hex(&format!("#{s}")))
}

pub fn status_id(s: FeatureStatus) -> &'static str {
    match s {
        FeatureStatus::HardwareVerified => "verified",
        FeatureStatus::Implemented => "implemented",
        FeatureStatus::Experimental => "experimental",
        FeatureStatus::Unsupported => "unsupported",
    }
}

fn status(s: FeatureStatus) -> Value {
    json!({"id": status_id(s), "label": s.label()})
}

pub fn feature_name(f: Feature) -> (&'static str, &'static str) {
    match f {
        Feature::ReadConfig => (
            "Read configuration",
            "Reading the settings stored on the mouse",
        ),
        Feature::Dpi => ("DPI stages", "Sensitivity levels and stage colours"),
        Feature::PollingRate => ("Polling rate", "Report rate 125 – 1000 Hz"),
        Feature::Lighting => ("Lighting", "RGB effects, speed and brightness"),
        Feature::ButtonMapping => ("Button mapping", "Assigning functions to the 15 buttons"),
        Feature::Macros => ("Onboard macros", "Macros stored in the mouse"),
        Feature::Battery => ("Battery level", "Charge level and charging state"),
        Feature::LinkStatus => ("Link status", "Receiver / mouse online state"),
        Feature::FactoryReset => ("Factory reset", "Restore the default settings"),
        Feature::ProfileImportExport => ("Profile files", "Import and export JSON profiles"),
        Feature::AppProfiles => (
            "Per-application profiles",
            "Switch profiles by active window",
        ),
    }
}

/// Icon for a model note, picked from its topic.
pub fn note_icon(note: &str) -> &'static str {
    let n = note.to_ascii_lowercase();
    if n.contains("windows") {
        "dialog-warning"
    } else if n.contains("wheel") || n.contains("dpi") {
        "input-mouse"
    } else if n.contains("colour") || n.contains("color") || n.contains("lighting") {
        "color-management"
    } else {
        "dialog-information"
    }
}

/// Small horizontal gradient hinting at what an effect looks like: the
/// preview animation sampled along x as if it were time.
fn swatch(
    e: LightingEffect,
    p: Option<&tuxmouse_core::model::EffectParams>,
    m: &ModelInfo,
    bri: bool,
) -> Vec<String> {
    let span = match e {
        LightingEffect::ColorfulStreaming => 2.2,
        LightingEffect::Breathing => 2.0 * 2.0 / 1.25,
        LightingEffect::Flicker => 0.66,
        LightingEffect::Neon => 6.0,
        _ => 4.0,
    };
    (0..=8)
        .map(|i| {
            let x = f64::from(i) / 8.0;
            let f = led::led_frame(
                e,
                p,
                m.lighting.max_speed,
                m.lighting.max_brightness,
                bri,
                x * span,
            );
            let l = f[2];
            let k = 0.1 + 0.9 * l.intensity;
            let c = |v: f64| ((v * k + 0.06).clamp(0.0, 1.0) * 255.0).round() as u8;
            format!(
                "#{:02x}{:02x}{:02x}",
                c(l.color.0),
                c(l.color.1),
                c(l.color.2)
            )
        })
        .collect()
}

/// Static model description.
pub fn model_json(m: &ModelInfo) -> Value {
    json!({
        "id": m.id,
        "name": m.name,
        "shortName": short_name(m.name),
        "buttons": m.buttons.iter().enumerate().map(|(i, b)| json!({
            "slot": i,
            "name": b.name,
            "location": b.location,
            "assignable": b.assignable,
            "badge": mouse_geom::badge(i),
            "defaultAction": crate::describe::action(&(b.default_action)(), None),
        })).collect::<Vec<_>>(),
        "dpi": {"min": m.dpi.min, "max": m.dpi.max, "step": m.dpi.step, "maxStages": m.dpi.max_stages},
        "pollingRates": m.polling_rates.iter().map(|r| r.hz()).collect::<Vec<_>>(),
        "maxSpeed": m.lighting.max_speed,
        "maxBrightness": m.lighting.max_brightness,
        "effects": m.effects.iter().map(|c| json!({
            "id": effect_id(c.effect),
            "label": c.effect.label(),
            "status": status(c.status),
            "speed": c.speed,
            "brightness": c.brightness,
            "direction": c.direction,
            "colors": c.colors,
            "presets": c.presets.iter().map(|p| json!({"color": hex(*p), "name": colour_name(*p)})).collect::<Vec<_>>(),
            "variableColors": c.variable_colors,
            "animated": led::is_animated(c.effect),
        })).collect::<Vec<_>>(),
        "lightingStatus": status(m.status(Feature::Lighting)),
        "macrosStatus": status(m.status(Feature::Macros)),
        "maxMacros": m.max_macros,
        "maxMacroEvents": m.max_macro_events,
        "features": m.features.iter().map(|(f, s)| {
            let (name, desc) = feature_name(*f);
            json!({"name": name, "description": desc, "status": status(*s)})
        }).collect::<Vec<_>>(),
        "notes": m.notes.iter().map(|n| json!({"text": n, "icon": note_icon(n)})).collect::<Vec<_>>(),
    })
}

/// "M811 RGB Pro" from "Redragon M811 RGB Pro".
pub fn short_name(full: &str) -> &str {
    match full.split_once(' ') {
        Some((_, rest)) if full.len() > 14 => rest,
        _ => full,
    }
}

/// Human-readable name of a colour ("Red"), or its hex code.
pub fn colour_name(c: Rgb) -> String {
    match c.name() {
        Some(n) => {
            let mut it = n.chars();
            it.next()
                .map(|f| f.to_uppercase().chain(it).collect())
                .unwrap_or_default()
        }
        None => c.to_hex(),
    }
}

/// The working configuration, decomposed for the pages.
pub fn config_json(cfg: &DeviceConfig, m: &ModelInfo) -> Value {
    let effect = cfg.lighting.effect;
    let caps = m.effect_caps(effect);
    let p = cfg
        .lighting
        .params
        .get(&effect)
        .cloned()
        .unwrap_or_default();
    // A variable list is shown as it is; a fixed number of colours is padded.
    let ncolors = caps.map_or(0, |c| {
        if c.variable_colors {
            p.colors.len().min(c.colors)
        } else {
            c.colors
        }
    });
    let colors: Vec<String> = (0..ncolors)
        .map(|i| hex(p.colors.get(i).copied().unwrap_or(Rgb::new(255, 255, 255))))
        .collect();
    let effects: Vec<Value> = m
        .effects
        .iter()
        .map(|c| {
            json!(swatch(
                c.effect,
                cfg.lighting.params.get(&c.effect),
                m,
                c.brightness
            ))
        })
        .collect();
    json!({
        "pollingRate": cfg.polling_rate.hz(),
        "dpi": {
            "current": cfg.dpi.current,
            "xy": cfg.dpi.xy_independent,
            "stages": cfg.dpi.stages.iter().map(|s| json!({"x": s.x, "y": s.y, "color": hex(s.color)})).collect::<Vec<_>>(),
        },
        "stageColor": cfg.dpi.stages.get(cfg.dpi.current).map(|s| hex(s.color)).unwrap_or_else(|| "#000000".into()),
        "effect": effect_id(effect),
        "effectLabel": effect.label(),
        "effectSupported": caps.is_some(),
        "effectStatus": caps.map(|c| status(c.status)).unwrap_or(Value::Null),
        "effectAnimated": led::is_animated(effect),
        "stillTime": led::still_time(effect, Some(&p), m.lighting.max_speed),
        "params": {"speed": p.speed, "brightness": p.brightness, "reverse": p.reverse, "colors": colors},
        "swatches": effects,
        "buttons": cfg.buttons.iter().map(|a| {
            let spec = ActionSpec::from_action(a, Some(cfg));
            serde_json::to_value(spec).unwrap_or(Value::Null)
        }).collect::<Vec<_>>(),
        "macros": cfg.macros.iter().map(|mac| json!({
            "name": mac.name,
            "events": mac.events.iter().map(|e| {
                let (label, icon) = macro_edit::event_label(e);
                let delay = if let MacroEvent::Delay(d) = e { i64::from(*d) } else { -1 };
                json!({"label": label, "icon": icon, "delay": delay})
            }).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

/// Header / no-device state.
pub fn status_json(s: &State) -> Value {
    let conn = s.status.connection.or(s.connection);
    json!({
        "link": match s.link {
            Link::NoDevice => "nodevice",
            Link::Offline => "offline",
            Link::Connected => "connected",
        },
        "connection": match conn {
            Some(ConnectionMode::Wired) => "wired",
            Some(ConnectionMode::Wireless) => "wireless",
            None => "",
        },
        "connectionLabel": match conn {
            Some(ConnectionMode::Wired) => "Wired (USB)",
            Some(ConnectionMode::Wireless) => "2.4 GHz wireless",
            None => "Unknown",
        },
        "firmware": s.status.firmware_id.clone().unwrap_or_else(|| "Unknown".into()),
        "devnode": s.devnode.as_ref().map(|d| d.display().to_string()).unwrap_or_else(|| "—".into()),
        "lastError": s.last_error.clone().unwrap_or_default(),
        "log": s.log.iter().rev().take(40).cloned().collect::<Vec<_>>().join("\n"),
    })
}

/// Profile library, default profile and per-application rules.
pub fn profiles_json(s: &State) -> Value {
    let default = s.settings.default_profile.as_deref();
    json!({
        "profiles": s.profiles.iter().map(|p| {
            let mut sub = format!(
                "{} DPI stages · {} · {} Hz",
                p.config.dpi.stages.len(),
                p.config.lighting.effect.label(),
                p.config.polling_rate.hz()
            );
            if default == Some(p.name.as_str()) {
                sub.push_str(" · default");
            }
            json!({
                "name": p.name,
                "summary": sub,
                "isDefault": default == Some(p.name.as_str()),
                "compatible": s.model.is_none_or(|m| m.id == p.model_id),
            })
        }).collect::<Vec<_>>(),
        "defaultProfile": default.unwrap_or(""),
        "rules": s.settings.app_rules.iter().map(|r| json!({"pattern": r.app_id_pattern, "profile": r.profile_name})).collect::<Vec<_>>(),
    })
}

/// The editor catalog (option lists) plus the illustration geometry.
pub fn static_json() -> Value {
    json!({
        "catalog": action::catalog(),
        "illustration": mouse_geom::illustration_json(),
        "maxDelay": macro_edit::MAX_DELAY_MS,
    })
}

/// Plain-text diagnostics report.
pub fn report(s: &State, toolkit: &str) -> String {
    let mut out = String::new();
    out.push_str(&format!("TuxMouse {}\n", tuxmouse_core::version::VERSION));
    out.push_str(&format!("{toolkit}\n"));
    out.push_str(&format!("Link: {:?}, simulated: {}\n", s.link, s.simulated));
    if let Some(m) = s.model {
        out.push_str(&format!(
            "Model: {} ({}) VID {:04x}\n",
            m.name, m.id, m.vendor_id
        ));
        for (f, st) in m.features {
            out.push_str(&format!("  {:?}: {}\n", f, st.label()));
        }
        for n in m.notes {
            out.push_str(&format!("  Note: {n}\n"));
        }
    }
    out.push_str(&format!(
        "Connection: {:?}\n",
        s.status.connection.or(s.connection)
    ));
    if let Some(d) = &s.devnode {
        out.push_str(&format!("Device node: {}\n", d.display()));
    }
    out.push_str(&format!(
        "Status: online={} battery={:?} charging={:?} firmware={:?}\n",
        s.status.online, s.status.battery_percent, s.status.charging, s.status.firmware_id
    ));
    if let Some(e) = &s.last_error {
        out.push_str(&format!("Last error: {e}\n"));
    }
    if let Some(cfg) = &s.device {
        out.push_str("Device configuration:\n");
        out.push_str(&serde_json::to_string_pretty(cfg).unwrap_or_default());
        out.push('\n');
    }
    out.push_str("Log:\n");
    for l in &s.log {
        out.push_str(l);
        out.push('\n');
    }
    out
}

/// Help for missing hidraw permissions: (message, command to copy).
/// With the rule installed (the Fedora package ships it) only re-applying
/// it is needed; otherwise the source checkout's install script.
pub fn udev_help(rule_installed: bool) -> (&'static str, &'static str) {
    use tuxmouse_hal::worker::{UDEV_SOURCE_INSTALL_CMD, UDEV_TRIGGER_CMD};
    if rule_installed {
        (
            "Permission denied: the udev rule is installed but not active for this mouse yet. \
             Replug the receiver, log out and back in, or run this command:",
            UDEV_TRIGGER_CMD,
        )
    } else {
        (
            "Permission denied: the TuxMouse udev rule is not installed. Install the tuxmouse \
             package, or run this from the TuxMouse source folder, then replug the receiver:",
            UDEV_SOURCE_INSTALL_CMD,
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parse_hex_rejects_non_ascii() {
        // Eight bytes with byte 2 inside a character.
        assert_eq!("a€€b".len(), 8);
        assert_eq!(parse_hex("a€€b"), None);
        assert_eq!(parse_hex("#ff102030"), Some(Rgb::new(0x10, 0x20, 0x30)));
    }

    #[test]
    fn udev_help_branches() {
        let (msg, cmd) = super::udev_help(true);
        assert!(cmd.starts_with("sudo udevadm trigger"));
        assert!(!msg.contains("source folder"));
        let (msg, cmd) = super::udev_help(false);
        assert_eq!(cmd, "scripts/install-udev.sh");
        assert!(msg.contains("source folder"));
    }

    use super::*;
    use crate::fake;

    #[test]
    fn config_snapshot_has_what_the_pages_read() {
        let cfg = fake::default_config(&fake::M811);
        let j = config_json(&cfg, &fake::M811);
        assert_eq!(j["dpi"]["stages"].as_array().unwrap().len(), 5);
        assert_eq!(j["dpi"]["stages"][0]["color"], "#ff0000");
        assert_eq!(j["stageColor"], "#ff0000");
        assert_eq!(j["buttons"].as_array().unwrap().len(), 16);
        assert_eq!(j["buttons"][0]["cat"], "mouse");
        assert_eq!(j["buttons"][7]["cat"], "raw");
        assert_eq!(j["effect"], "ColorfulStreaming");
        assert_eq!(
            j["swatches"].as_array().unwrap().len(),
            fake::M811.effects.len()
        );
        let m = model_json(&fake::M811);
        assert_eq!(m["shortName"], "M811 RGB Pro");
        assert_eq!(m["buttons"][8]["badge"], "1");
        assert_eq!(m["buttons"][7]["assignable"], false);
        assert_eq!(m["buttons"][8]["assignable"], true);
        assert!(
            m["effects"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["id"] == "Steady"
                    && e["presets"].as_array().unwrap().len() == 7
                    && e["variableColors"] == false)
        );
        assert!(
            m["effects"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["id"] == "Breathing" && e["variableColors"] == true)
        );
    }

    #[test]
    fn variable_colour_lists_are_not_padded() {
        let mut cfg = fake::default_config(&fake::M811);
        cfg.lighting.effect = LightingEffect::Breathing;
        let p = cfg
            .lighting
            .params
            .get_mut(&LightingEffect::Breathing)
            .unwrap();
        p.colors.truncate(1);
        let j = config_json(&cfg, &fake::M811);
        assert_eq!(j["params"]["colors"], json!(["#ff0000"]));
    }

    #[test]
    fn hex_colours_round_trip() {
        let c = Rgb::new(1, 128, 255);
        assert_eq!(parse_hex(&hex(c)), Some(c));
        assert_eq!(parse_hex("#ff0180ff"), Some(c));
        assert_eq!(parse_hex("nope"), None);
    }

    #[test]
    fn status_and_report_without_device() {
        let s = State::default();
        assert_eq!(status_json(&s)["link"], "nodevice");
        assert!(report(&s, "Qt 6").contains("Link: NoDevice"));
        assert_eq!(profiles_json(&s)["profiles"].as_array().unwrap().len(), 0);
        assert!(static_json()["catalog"]["categories"].is_array());
    }
}
