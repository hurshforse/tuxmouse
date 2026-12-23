//! Implementation of the model-level subcommands. Everything writes to a caller
//! supplied `Write` so tests can capture output; all device access goes through
//! the `MouseDriver` trait (never raw reports).

use crate::session::{CliError, Session};
use crate::spec;
use std::borrow::Cow;
use std::io::{IsTerminal, Write};
use std::path::Path;
use tuxmouse_core::caps::FeatureStatus;
use tuxmouse_core::model::{
    ButtonAction, ConnectionMode, DeviceConfig, DeviceStatus, DpiStage, EffectParams, Rgb,
};
use tuxmouse_core::profile::ProfileFile;
use tuxmouse_core::validate::validate_against;
use tuxmouse_core::{describe, describe_macro_event};

type Res = Result<(), CliError>;

/// Untrusted text made safe to print: control characters (terminal escape
/// sequences) become U+FFFD.
pub fn clean(s: &str) -> Cow<'_, str> {
    if s.contains(char::is_control) {
        Cow::Owned(s.replace(char::is_control, "\u{fffd}"))
    } else {
        Cow::Borrowed(s)
    }
}

/// [`clean`] for multi-line messages: line breaks are kept.
pub fn clean_lines(s: &str) -> String {
    s.split('\n').map(clean).collect::<Vec<_>>().join("\n")
}

/// How a write is confirmed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Confirm {
    /// `--yes` given.
    Yes,
    /// Ask on the terminal if stdin is a tty, otherwise refuse.
    Ask,
}

fn conn_label(c: ConnectionMode) -> &'static str {
    match c {
        ConnectionMode::Wired => "wired",
        ConnectionMode::Wireless => "2.4 GHz wireless",
    }
}

/// Status, failing with a friendly message when the mouse is asleep.
fn online_status(s: &mut Session) -> Result<DeviceStatus, CliError> {
    let st = s.driver.read_status()?;
    if !st.online {
        return Err(CliError(
            "The mouse is offline (asleep or switched off). Move it or press a button to wake it, then try again."
                .into(),
        ));
    }
    Ok(st)
}

fn read_cfg(s: &mut Session) -> Result<DeviceConfig, CliError> {
    online_status(s)?;
    Ok(s.driver.read_config()?)
}

// ---------------------------------------------------------------------------
// info
// ---------------------------------------------------------------------------

pub fn info(s: &mut Session, out: &mut dyn Write) -> Res {
    let st = s.driver.read_status()?;
    writeln!(out, "Model:        {} ({})", s.model.name, s.model.id)?;
    writeln!(
        out,
        "Device:       {:04x}:{:04x}  {}",
        s.model.vendor_id,
        s.pid,
        if s.simulated {
            "simulated (no hardware)".to_string()
        } else {
            s.origin.clone()
        }
    )?;
    writeln!(out, "Connection:   {}", conn_label(s.connection))?;
    writeln!(
        out,
        "Firmware ID:  {}",
        st.firmware_id.as_deref().unwrap_or("unknown")
    )?;
    writeln!(
        out,
        "Online:       {}",
        if st.online {
            "yes"
        } else {
            "no (mouse asleep or off)"
        }
    )?;
    match st.battery_percent {
        Some(p) => writeln!(
            out,
            "Battery:      {p}%{}",
            match st.charging {
                Some(true) => " (charging)",
                Some(false) => " (not charging)",
                None => "",
            }
        )?,
        None => writeln!(out, "Battery:      unknown")?,
    }
    writeln!(out, "\nFeatures:")?;
    for (f, status) in s.model.features {
        let mark = match status {
            FeatureStatus::HardwareVerified => "+",
            FeatureStatus::Implemented => "~",
            FeatureStatus::Experimental => "?",
            FeatureStatus::Unsupported => "-",
        };
        writeln!(out, "  {mark} {:<22} {}", format!("{f:?}"), status.label())?;
    }
    if !s.model.notes.is_empty() {
        writeln!(out, "\nNotes:")?;
        for n in s.model.notes {
            writeln!(out, "  - {n}")?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// dump
// ---------------------------------------------------------------------------

pub fn dump(s: &mut Session, json: bool, out: &mut dyn Write) -> Res {
    let status = online_status(s)?;
    let cfg = s.driver.read_config()?;
    if json {
        let v = serde_json::json!({
            "model_id": s.model.id,
            "model": s.model.name,
            "connection": s.connection,
            "status": status,
            "config": cfg,
        });
        writeln!(
            out,
            "{}",
            serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?
        )?;
        return Ok(());
    }
    writeln!(out, "{} ({})", s.model.name, conn_label(s.connection))?;
    writeln!(out, "\nPolling rate: {} Hz", cfg.polling_rate.hz())?;
    writeln!(
        out,
        "\nDPI stages ({}{}):",
        cfg.dpi.stages.len(),
        if cfg.dpi.xy_independent {
            ", X/Y independent"
        } else {
            ""
        }
    )?;
    for (i, st) in cfg.dpi.stages.iter().enumerate() {
        let dpi = if cfg.dpi.xy_independent {
            format!("{}x{}", st.x, st.y)
        } else {
            st.x.to_string()
        };
        writeln!(
            out,
            "  {} {}  {:>6}  {}",
            if i == cfg.dpi.current { ">" } else { " " },
            i + 1,
            dpi,
            st.color.to_hex()
        )?;
    }
    writeln!(out, "\nLighting: {}", cfg.lighting.effect.label())?;
    if let Some(p) = cfg.lighting.active_params() {
        let caps = s.model.effect_caps(cfg.lighting.effect);
        if caps.is_some_and(|c| c.speed) {
            writeln!(
                out,
                "  speed:      {}/{}",
                p.speed, s.model.lighting.max_speed
            )?;
        }
        if caps.is_some_and(|c| c.brightness) {
            writeln!(
                out,
                "  brightness: {}/{}",
                p.brightness, s.model.lighting.max_brightness
            )?;
        }
        if !p.colors.is_empty() {
            writeln!(out, "  colors:     {}", colors_str(&p.colors))?;
        }
    }
    writeln!(out, "\nButtons:")?;
    for (i, a) in cfg.buttons.iter().enumerate() {
        let info = s.model.buttons.get(i);
        if info.is_some_and(|b| !b.assignable) {
            continue;
        }
        let default = info.is_some_and(|b| (b.default_action)() == *a);
        writeln!(
            out,
            "  {:>2}  {:<16} {}{}",
            i + 1,
            info.map_or("?", |b| b.name),
            describe(a),
            if default { "" } else { "  (changed)" }
        )?;
    }
    if !cfg.macros.is_empty() {
        writeln!(out, "\nMacros:")?;
        for (i, m) in cfg.macros.iter().enumerate() {
            let ev: Vec<String> = m.events.iter().map(describe_macro_event).collect();
            writeln!(
                out,
                "  {:>2}  {:<12} {}",
                i + 1,
                clean(&m.name),
                ev.join(", ")
            )?;
        }
    } else if s.model.max_macros > 0 {
        writeln!(
            out,
            "\nMacros: none read (macros are experimental; use --experimental)"
        )?;
    }
    Ok(())
}

fn colors_str(c: &[Rgb]) -> String {
    c.iter().map(|c| c.to_hex()).collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------------
// change summary + confirmation + write
// ---------------------------------------------------------------------------

fn dpi_str(c: &DeviceConfig) -> String {
    c.dpi
        .stages
        .iter()
        .map(|s| {
            if c.dpi.xy_independent && s.x != s.y {
                format!("{}x{}", s.x, s.y)
            } else {
                s.x.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Human-readable list of everything that differs between `a` and `b`.
pub fn diff(s: &Session, a: &DeviceConfig, b: &DeviceConfig) -> Vec<String> {
    let mut v = Vec::new();
    if a.polling_rate != b.polling_rate {
        v.push(format!(
            "Polling rate: {} Hz -> {} Hz",
            a.polling_rate.hz(),
            b.polling_rate.hz()
        ));
    }
    let stage_vals =
        |c: &DeviceConfig| -> Vec<(u32, u32)> { c.dpi.stages.iter().map(|s| (s.x, s.y)).collect() };
    if stage_vals(a) != stage_vals(b) || a.dpi.xy_independent != b.dpi.xy_independent {
        v.push(format!("DPI stages: [{}] -> [{}]", dpi_str(a), dpi_str(b)));
    }
    let colors = |c: &DeviceConfig| -> Vec<Rgb> { c.dpi.stages.iter().map(|s| s.color).collect() };
    if colors(a) != colors(b) {
        v.push(format!(
            "DPI stage colors: {} -> {}",
            colors_str(&colors(a)),
            colors_str(&colors(b))
        ));
    }
    if a.dpi.current != b.dpi.current {
        v.push(format!(
            "Current DPI stage: {} -> {}",
            a.dpi.current + 1,
            b.dpi.current + 1
        ));
    }
    if a.lighting.effect != b.lighting.effect {
        v.push(format!(
            "Lighting effect: {} -> {}",
            a.lighting.effect.label(),
            b.lighting.effect.label()
        ));
    }
    for (eff, pb) in &b.lighting.params {
        let default = EffectParams::default();
        let pa = a.lighting.params.get(eff).unwrap_or(&default);
        let name = eff.label();
        if pa.speed != pb.speed {
            v.push(format!("{name} speed: {} -> {}", pa.speed, pb.speed));
        }
        if pa.brightness != pb.brightness {
            v.push(format!(
                "{name} brightness: {} -> {}",
                pa.brightness, pb.brightness
            ));
        }
        if pa.reverse != pb.reverse {
            v.push(format!("{name} reverse: {} -> {}", pa.reverse, pb.reverse));
        }
        if pa.colors != pb.colors {
            v.push(format!(
                "{name} colors: [{}] -> [{}]",
                colors_str(&pa.colors),
                colors_str(&pb.colors)
            ));
        }
    }
    for (i, (x, y)) in a.buttons.iter().zip(&b.buttons).enumerate() {
        if x != y {
            let name = s.model.buttons.get(i).map_or("?", |b| b.name);
            v.push(format!(
                "Button {} ({name}): {} -> {}",
                i + 1,
                describe(x),
                describe(y)
            ));
        }
    }
    // Only slots that will actually be (re)written count; the driver never
    // clears slots past the end of the new list.
    let changed: Vec<String> = b
        .macros
        .iter()
        .enumerate()
        .filter(|(i, m)| a.macros.get(*i) != Some(*m))
        .map(|(i, _)| (i + 1).to_string())
        .collect();
    if !changed.is_empty() {
        v.push(format!("Macros: slot(s) {} rewritten", changed.join(", ")));
    }
    v
}

fn confirmed(confirm: Confirm, prompt: &str, out: &mut dyn Write) -> Result<bool, CliError> {
    match confirm {
        Confirm::Yes => Ok(true),
        Confirm::Ask => {
            if !std::io::stdin().is_terminal() {
                return Err(CliError(
                    "Refusing to write without confirmation: pass --yes (stdin is not a terminal)."
                        .into(),
                ));
            }
            write!(out, "{prompt} [y/N] ")?;
            out.flush()?;
            let mut line = String::new();
            std::io::stdin().read_line(&mut line)?;
            Ok(matches!(line.trim().to_lowercase().as_str(), "y" | "yes"))
        }
    }
}

/// Validates, prints the planned changes, confirms and writes `after`.
fn commit(
    s: &mut Session,
    before: &DeviceConfig,
    mut after: DeviceConfig,
    confirm: Confirm,
    out: &mut dyn Write,
) -> Res {
    // The driver never clears macro slots past the end of the list it is given,
    // so keep the device's trailing macros instead of pretending to delete them.
    if s.experimental && after.macros.len() < before.macros.len() {
        let kept = before.macros.len() - after.macros.len();
        after
            .macros
            .extend_from_slice(&before.macros[after.macros.len()..]);
        writeln!(
            out,
            "Note: removing macros is not supported; {kept} trailing macro slot(s) on the mouse are left unchanged."
        )?;
    }
    if let Err(issues) = validate_against(&after, s.model, s.experimental, Some(before)) {
        let list: Vec<String> = issues.iter().map(|i| format!("  - {i}")).collect();
        return Err(CliError(format!(
            "Invalid configuration:\n{}",
            list.join("\n")
        )));
    }
    let changes = diff(s, before, &after);
    if changes.is_empty() {
        writeln!(out, "No changes: the mouse already has these settings.")?;
        return Ok(());
    }
    writeln!(
        out,
        "The following will be written to the {} ({}{}):",
        s.model.name,
        conn_label(s.connection),
        if s.simulated { ", simulated" } else { "" }
    )?;
    for c in &changes {
        writeln!(out, "  * {c}")?;
    }
    if !confirmed(confirm, "Write these changes?", out)? {
        writeln!(out, "Aborted; nothing was written.")?;
        return Ok(());
    }
    s.driver.write_config(&after)?;
    writeln!(out, "Applied and verified.")?;
    Ok(())
}

// ---------------------------------------------------------------------------
// set ...
// ---------------------------------------------------------------------------

const DEFAULT_STAGE_COLORS: [Rgb; 5] = [
    Rgb::new(0xff, 0x00, 0x00),
    Rgb::new(0x00, 0xff, 0x00),
    Rgb::new(0x00, 0x00, 0xff),
    Rgb::new(0xff, 0xff, 0x00),
    Rgb::new(0xff, 0x00, 0xff),
];

pub fn set_dpi(
    s: &mut Session,
    stages: &str,
    current: Option<usize>,
    confirm: Confirm,
    out: &mut dyn Write,
) -> Res {
    let values = spec::parse_dpi_list(stages)?;
    let before = read_cfg(s)?;
    let mut after = before.clone();
    after.dpi.stages = values
        .iter()
        .enumerate()
        .map(|(i, v)| DpiStage {
            x: *v,
            y: *v,
            color: before
                .dpi
                .stages
                .get(i)
                .map_or(DEFAULT_STAGE_COLORS[i % DEFAULT_STAGE_COLORS.len()], |s| {
                    s.color
                }),
        })
        .collect();
    after.dpi.current = match current {
        Some(0) => return Err("--current is 1-based (1 = first stage)".into()),
        Some(n) if n > values.len() => {
            return Err(CliError(format!(
                "--current {n} is out of range: only {} stage(s) given",
                values.len()
            )));
        }
        Some(n) => n - 1,
        None if before.dpi.current < values.len() => before.dpi.current,
        None => 0,
    };
    commit(s, &before, after, confirm, out)
}

pub fn set_polling(s: &mut Session, rate: &str, confirm: Confirm, out: &mut dyn Write) -> Res {
    let rate = spec::parse_polling(rate)?;
    let before = read_cfg(s)?;
    let mut after = before.clone();
    after.polling_rate = rate;
    commit(s, &before, after, confirm, out)
}

pub struct LightingArgs<'a> {
    pub effect: &'a str,
    pub speed: Option<u8>,
    pub brightness: Option<u8>,
    pub colors: &'a [String],
}

pub fn set_lighting(
    s: &mut Session,
    a: &LightingArgs,
    confirm: Confirm,
    out: &mut dyn Write,
) -> Res {
    let effect = spec::parse_effect(a.effect, s.model)?;
    let caps = *s.model.effect_caps(effect).ok_or_else(|| {
        CliError(format!(
            "{} does not support the {} effect.",
            s.model.name,
            effect.label()
        ))
    })?;
    let name = effect.label();
    if let Some(v) = a.speed {
        if !caps.speed {
            return Err(CliError(format!("The {name} effect has no speed setting.")));
        }
        if v > s.model.lighting.max_speed {
            return Err(CliError(format!(
                "--speed must be 0..={}.",
                s.model.lighting.max_speed
            )));
        }
    }
    if let Some(v) = a.brightness {
        if !caps.brightness {
            return Err(CliError(format!(
                "The {name} effect has no brightness setting."
            )));
        }
        if v > s.model.lighting.max_brightness {
            return Err(CliError(format!(
                "--brightness must be 0..={}.",
                s.model.lighting.max_brightness
            )));
        }
    }
    let mut colors = Vec::new();
    for c in a.colors.iter().flat_map(|c| c.split(',')) {
        if !c.trim().is_empty() {
            colors.push(spec::parse_color(c)?);
        }
    }
    if !a.colors.is_empty() && colors.is_empty() {
        return Err(CliError(
            "--color was given without a colour (use #rrggbb or a name such as red).".into(),
        ));
    }
    if !colors.is_empty() {
        if caps.colors == 0 {
            return Err(CliError(format!(
                "The {name} effect does not use custom colors."
            )));
        }
        if colors.len() > caps.colors {
            return Err(CliError(format!(
                "The {name} effect takes at most {} color(s), got {}.",
                caps.colors,
                colors.len()
            )));
        }
        if !caps.variable_colors && colors.len() < caps.colors {
            return Err(CliError(format!(
                "The {name} effect takes exactly {} colors, got {}.",
                caps.colors,
                colors.len()
            )));
        }
    }
    let before = read_cfg(s)?;
    let mut after = before.clone();
    after.lighting.effect = effect;
    let p = after.lighting.params.entry(effect).or_default();
    if let Some(v) = a.speed {
        p.speed = v;
    }
    if let Some(v) = a.brightness {
        p.brightness = v;
    }
    if !colors.is_empty() {
        p.colors = colors;
    }
    commit(s, &before, after, confirm, out)
}

pub fn set_button(
    s: &mut Session,
    slot: &str,
    action: &str,
    confirm: Confirm,
    out: &mut dyn Write,
) -> Res {
    let idx = spec::parse_slot(slot, s.model)?;
    let action: ButtonAction = spec::parse_action(action)?;
    if let ButtonAction::Media(k) = &action {
        if !tuxmouse_core::keys::media_linux_support(*k) {
            writeln!(
                out,
                "Warning: \"{}\" works on Windows only (mouse firmware quirk); it will do nothing on Linux.",
                tuxmouse_core::keys::media_label(*k)
            )?;
        }
    }
    let before = read_cfg(s)?;
    let mut after = before.clone();
    let slot_ref = after
        .buttons
        .get_mut(idx)
        .ok_or_else(|| CliError(format!("The mouse reported no button {}.", idx + 1)))?;
    *slot_ref = action;
    commit(s, &before, after, confirm, out)
}

// ---------------------------------------------------------------------------
// export / import / reset
// ---------------------------------------------------------------------------

pub fn export(
    s: &mut Session,
    file: &Path,
    name: Option<&str>,
    confirm: Confirm,
    out: &mut dyn Write,
) -> Res {
    let cfg = read_cfg(s)?;
    let name = name
        .map(str::to_string)
        .or_else(|| file.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "profile".into());
    let profile = ProfileFile::new(name, "", s.model.id, cfg);
    if file.exists()
        && !confirmed(
            confirm,
            &format!("{} exists. Overwrite?", file.display()),
            out,
        )?
    {
        writeln!(out, "Aborted; file not changed.")?;
        return Ok(());
    }
    tuxmouse_core::store::atomic_write(file, profile.to_json_pretty().as_bytes())
        .map_err(|e| CliError(e.to_string()))?;
    writeln!(
        out,
        "Exported {} ({}) to {}",
        clean(&profile.name),
        s.model.name,
        file.display()
    )?;
    if !s.experimental && s.model.max_macros > 0 {
        writeln!(
            out,
            "Note: macros were not read, so the file contains none (macros are experimental; use --experimental)"
        )?;
    }
    for (i, a) in profile.config.buttons.iter().enumerate() {
        let Some(button) = s.model.buttons.get(i).filter(|b| b.assignable) else {
            continue;
        };
        if let ButtonAction::Macro { slot, .. } = a {
            if usize::from(*slot) >= profile.config.macros.len() {
                writeln!(
                    out,
                    "Warning: button {} ({}) runs macro {}, which the file does not contain.",
                    i + 1,
                    button.name,
                    u32::from(*slot) + 1
                )?;
            }
        }
    }
    Ok(())
}

pub fn import(s: &mut Session, file: &Path, confirm: Confirm, out: &mut dyn Write) -> Res {
    let text = tuxmouse_core::store::read_text(file)
        .map_err(|e| CliError(format!("Cannot read {}: {e}", file.display())))?;
    let mut profile = ProfileFile::from_json_for_model(&text, s.model.id)
        .map_err(|e| CliError(format!("{}: {e}", file.display())))?;
    let before = read_cfg(s)?;
    writeln!(
        out,
        "Profile \"{}\" from {}",
        clean(&profile.name),
        file.display()
    )?;
    s.model
        .keep_fixed_buttons(&mut profile.config.buttons, &before.buttons);
    commit(s, &before, profile.config, confirm, out)
}

pub fn reset(s: &mut Session, confirm: Confirm, out: &mut dyn Write) -> Res {
    if confirm != Confirm::Yes {
        return Err(CliError(
            "Refusing to factory-reset without --yes. This erases the DPI, lighting, button and macro settings of the current connection mode."
                .into(),
        ));
    }
    online_status(s)?;
    writeln!(
        out,
        "Factory reset: the {} ({}{}) will return to its default DPI, lighting, buttons and macros.",
        s.model.name,
        conn_label(s.connection),
        if s.simulated { ", simulated" } else { "" }
    )?;
    s.driver.factory_reset()?;
    writeln!(out, "Factory reset done. Current settings:\n")?;
    dump(s, false, out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::simulated;
    use tuxmouse_core::model::{LightingEffect, MouseButton, PollingRate};

    fn sim() -> Session {
        simulated(0x002F, false).unwrap()
    }

    fn run<F: FnOnce(&mut Session, &mut Vec<u8>) -> Res>(s: &mut Session, f: F) -> (Res, String) {
        let mut buf = Vec::new();
        let r = f(s, &mut buf);
        (r, String::from_utf8(buf).unwrap())
    }

    #[test]
    fn info_and_dump() {
        let mut s = sim();
        let (r, o) = run(&mut s, |s, w| info(s, w));
        r.unwrap();
        assert!(
            o.contains("Redragon") && o.contains("2911") && o.contains("32%"),
            "{o}"
        );
        assert!(o.contains("Features:") && o.contains("Hardware verified"));
        assert!(
            o.contains("Notes:") && o.contains("DPI-stage indicator"),
            "{o}"
        );
        let (r, o) = run(&mut s, |s, w| dump(s, false, w));
        r.unwrap();
        assert!(
            o.contains("125 Hz") && o.contains("1000") && o.contains("26000"),
            "{o}"
        );
        assert!(
            o.contains("Colorful Streaming") && o.contains("Left click"),
            "{o}"
        );
        let (r, o) = run(&mut s, |s, w| dump(s, true, w));
        r.unwrap();
        let v: serde_json::Value = serde_json::from_str(&o).unwrap();
        assert_eq!(v["config"]["polling_rate"], "Hz125");
        assert_eq!(v["status"]["battery_percent"], 32);
    }

    #[test]
    fn set_dpi_roundtrip() {
        let mut s = sim();
        let (r, o) = run(&mut s, |s, w| {
            set_dpi(s, "800,1600,3200", Some(2), Confirm::Yes, w)
        });
        r.unwrap();
        assert!(
            o.contains("DPI stages") && o.contains("800, 1600, 3200") && o.contains("Applied"),
            "{o}"
        );
        let cfg = s.driver.read_config().unwrap();
        let v: Vec<u32> = cfg.dpi.stages.iter().map(|s| s.x).collect();
        assert_eq!(v, [800, 1600, 3200]);
        assert_eq!(cfg.dpi.current, 1);
        // Same again: no change.
        let (r, o) = run(&mut s, |s, w| {
            set_dpi(s, "800,1600,3200", Some(2), Confirm::Yes, w)
        });
        r.unwrap();
        assert!(o.contains("No changes"), "{o}");
    }

    #[test]
    fn set_dpi_errors_do_not_write() {
        let mut s = sim();
        let (r, _) = run(&mut s, |s, w| set_dpi(s, "830", None, Confirm::Yes, w));
        assert!(r.unwrap_err().0.contains("Invalid configuration"));
        let (r, _) = run(&mut s, |s, w| set_dpi(s, "800", Some(2), Confirm::Yes, w));
        assert!(r.is_err());
        let (r, _) = run(&mut s, |s, w| set_dpi(s, "x", None, Confirm::Yes, w));
        assert!(r.is_err());
    }

    #[test]
    fn set_polling_roundtrip() {
        let mut s = sim();
        let (r, o) = run(&mut s, |s, w| set_polling(s, "1000", Confirm::Yes, w));
        r.unwrap();
        assert!(o.contains("125 Hz -> 1000 Hz"), "{o}");
        assert_eq!(
            s.driver.read_config().unwrap().polling_rate,
            PollingRate::Hz1000
        );
        assert!(
            run(&mut s, |s, w| set_polling(s, "333", Confirm::Yes, w))
                .0
                .is_err()
        );
    }

    #[test]
    fn set_lighting_roundtrip_and_caps() {
        let mut s = sim();
        let args = LightingArgs {
            effect: "breathing",
            speed: Some(3),
            brightness: Some(2),
            colors: &["#ff0000,#00ff00".to_string()],
        };
        let (r, o) = run(&mut s, |s, w| set_lighting(s, &args, Confirm::Yes, w));
        r.unwrap();
        assert!(o.contains("Breathing"), "{o}");
        let cfg = s.driver.read_config().unwrap();
        assert_eq!(cfg.lighting.effect, LightingEffect::Breathing);
        let p = cfg.lighting.active_params().unwrap();
        assert_eq!((p.speed, p.brightness), (3, 2));
        assert_eq!(p.colors, [Rgb::new(255, 0, 0), Rgb::new(0, 255, 0)]);
        // Neon has no brightness; Steady takes one colour only.
        let bad = LightingArgs {
            effect: "neon",
            speed: None,
            brightness: Some(1),
            colors: &[],
        };
        assert!(
            run(&mut s, |s, w| set_lighting(s, &bad, Confirm::Yes, w))
                .0
                .is_err()
        );
        let bad = LightingArgs {
            effect: "steady",
            speed: None,
            brightness: None,
            colors: &["#fff000,#000fff".to_string()],
        };
        assert!(
            run(&mut s, |s, w| set_lighting(s, &bad, Confirm::Yes, w))
                .0
                .is_err()
        );
        let off = LightingArgs {
            effect: "off",
            speed: None,
            brightness: None,
            colors: &[],
        };
        // Off (mode byte 0) is hardware-verified and always allowed.
        run(&mut s, |s, w| set_lighting(s, &off, Confirm::Yes, w))
            .0
            .unwrap();
        assert_eq!(
            s.driver.read_config().unwrap().lighting.effect,
            LightingEffect::Off
        );
        // Effects that render nothing are not offered.
        let wave = LightingArgs {
            effect: "wave",
            speed: None,
            brightness: None,
            colors: &[],
        };
        assert!(
            run(&mut s, |s, w| set_lighting(s, &wave, Confirm::Yes, w))
                .0
                .is_err()
        );
        // Steady takes any colour, by name or hex.
        fn steady(c: &[String]) -> LightingArgs<'_> {
            LightingArgs {
                effect: "steady",
                speed: None,
                brightness: Some(3),
                colors: c,
            }
        }
        for (given, want) in [
            ("orange", Rgb::new(255, 128, 0)),
            ("#ff286e", Rgb::new(0xff, 0x28, 0x6e)),
        ] {
            run(&mut s, |s, w| {
                set_lighting(s, &steady(&[given.to_string()]), Confirm::Yes, w)
            })
            .0
            .unwrap();
            let cfg = s.driver.read_config().unwrap();
            assert_eq!(cfg.lighting.effect, LightingEffect::Steady);
            assert_eq!(cfg.lighting.active_params().unwrap().colors, [want]);
        }
        // Flicker alternates exactly two colours.
        let one = LightingArgs {
            effect: "flicker",
            speed: None,
            brightness: None,
            colors: &["red".to_string()],
        };
        let (r, _) = run(&mut s, |s, w| set_lighting(s, &one, Confirm::Yes, w));
        let e = r.unwrap_err().0;
        assert!(e.contains("exactly 2"), "{e}");
    }

    #[test]
    fn steady_profile_from_the_old_version_still_applies() {
        let file = std::env::temp_dir().join(format!("tuxmouse-old-{}.json", std::process::id()));
        // The old version saved a preset as its RGB value (orange here); the device's own
        // list holds a different orange, so it goes into entry 0.
        let mut s = sim();
        let mut cfg = s.driver.read_config().unwrap();
        cfg.lighting.effect = LightingEffect::Steady;
        let p = cfg
            .lighting
            .params
            .get_mut(&LightingEffect::Steady)
            .unwrap();
        p.colors = vec![Rgb::new(255, 128, 0)];
        let old = ProfileFile::new("old", "", s.model.id, cfg.clone());
        std::fs::write(&file, old.to_json_pretty()).unwrap();
        run(&mut s, |s, w| import(s, &file, Confirm::Yes, w))
            .0
            .unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(s.driver.read_config().unwrap().lighting, cfg.lighting);
    }

    #[test]
    fn unrelated_edit_passes_while_device_is_in_an_unlisted_lighting_mode() {
        // Mode 4 (Colorful Tail) renders nothing on this firmware and is not offered, but
        // the mouse's own effect button can select it; unrelated edits must still work.
        let sim = tuxmouse_hal::SimulatedM811::dongle().with_lighting_mode(4);
        let mut s = crate::session::simulated_with(sim, false).unwrap();
        assert_eq!(
            s.driver.read_config().unwrap().lighting.effect,
            LightingEffect::ColorfulTail
        );
        run(&mut s, |s, w| {
            set_button(s, "side3", "key:ctrl+shift+a", Confirm::Yes, w)
        })
        .0
        .unwrap();
        let cfg = s.driver.read_config().unwrap();
        assert_eq!(describe(&cfg.buttons[10]), "Ctrl+Shift+A");
        assert_eq!(cfg.lighting.effect, LightingEffect::ColorfulTail);
    }

    #[test]
    fn set_button_roundtrip() {
        let mut s = sim();
        let (r, o) = run(&mut s, |s, w| {
            set_button(s, "side3", "key:ctrl+shift+a", Confirm::Yes, w)
        });
        r.unwrap();
        assert!(
            o.contains("Button 11 (Side key 3)") && o.contains("Ctrl+Shift+A"),
            "{o}"
        );
        let cfg = s.driver.read_config().unwrap();
        assert_eq!(describe(&cfg.buttons[10]), "Ctrl+Shift+A");
        run(&mut s, |s, w| {
            set_button(s, "back", "dpi:up", Confirm::Yes, w)
        })
        .0
        .unwrap();
        run(&mut s, |s, w| {
            set_button(s, "forward", "disable", Confirm::Yes, w)
        })
        .0
        .unwrap();
        let cfg = s.driver.read_config().unwrap();
        assert_eq!(cfg.buttons[4], ButtonAction::Disabled);
        run(&mut s, |s, w| {
            set_button(s, "side1", "media:volup", Confirm::Yes, w)
        })
        .0
        .unwrap();
        assert_eq!(
            s.driver.read_config().unwrap().buttons[8],
            ButtonAction::Media(tuxmouse_core::model::MediaKey::VolumeUp)
        );
        let (r, o) = run(&mut s, |s, w| {
            set_button(s, "side2", "media:email", Confirm::Yes, w)
        });
        r.unwrap();
        assert!(o.contains("Windows only"), "{o}");
        // A firmware function the driver cannot encode fails cleanly and changes nothing.
        let (r, _) = run(&mut s, |s, w| {
            set_button(s, "side2", "dpi:lock:20000", Confirm::Yes, w)
        });
        assert!(r.is_err());
        assert_eq!(
            s.driver.read_config().unwrap().buttons[3],
            ButtonAction::Special(tuxmouse_core::model::SpecialFunction::DpiUp)
        );
    }

    #[test]
    fn validation_rejects_no_left_click() {
        let mut s = sim();
        let (r, _) = run(&mut s, |s, w| {
            set_button(s, "left", "disable", Confirm::Yes, w)
        });
        assert!(
            r.unwrap_err()
                .0
                .contains("At least one button must be configured as click!")
        );
        // Moving left to another button first is fine.
        run(&mut s, |s, w| {
            set_button(s, "side1", "left", Confirm::Yes, w)
        })
        .0
        .unwrap();
        run(&mut s, |s, w| {
            set_button(s, "left", "right", Confirm::Yes, w)
        })
        .0
        .unwrap();
        assert_eq!(
            s.driver.read_config().unwrap().buttons[0],
            ButtonAction::Mouse(MouseButton::Right)
        );
    }

    #[test]
    fn writes_need_confirmation_without_tty() {
        let mut s = sim();
        // `cargo test` has no tty on stdin only when piped; accept either refusal or abort.
        let (r, o) = run(&mut s, |s, w| set_polling(s, "500", Confirm::Ask, w));
        if std::io::stdin().is_terminal() {
            return;
        }
        assert!(r.unwrap_err().0.contains("--yes"), "{o}");
        assert_eq!(
            s.driver.read_config().unwrap().polling_rate,
            PollingRate::Hz125
        );
    }

    #[test]
    fn export_import_roundtrip() {
        let dir = std::env::temp_dir().join(format!("tuxmousectl-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("p.json");
        let mut s = sim();
        run(&mut s, |s, w| set_polling(s, "500", Confirm::Yes, w))
            .0
            .unwrap();
        let (r, o) = run(&mut s, |s, w| {
            export(s, &file, Some("Mine"), Confirm::Yes, w)
        });
        r.unwrap();
        assert!(o.contains("Exported"));
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("tuxmouse-profile") && text.contains("Hz500"));
        // Import into a fresh mouse.
        let mut s2 = sim();
        let (r, o) = run(&mut s2, |s, w| import(s, &file, Confirm::Yes, w));
        r.unwrap();
        assert!(
            o.contains("Polling rate: 125 Hz -> 500 Hz") && o.contains("Applied"),
            "{o}"
        );
        assert_eq!(
            s2.driver.read_config().unwrap().polling_rate,
            PollingRate::Hz500
        );
        // Bad files.
        std::fs::write(&file, "{ nope").unwrap();
        assert!(
            run(&mut s2, |s, w| import(s, &file, Confirm::Yes, w))
                .0
                .is_err()
        );
        assert!(
            run(&mut s2, |s, w| import(
                s,
                &dir.join("missing.json"),
                Confirm::Yes,
                w
            ))
            .0
            .is_err()
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn control_characters_in_names_are_not_printed() {
        assert!(matches!(clean("plain é"), Cow::Borrowed("plain é")));
        assert_eq!(
            clean("a\x1b[2J\r\nb\u{9b}"),
            "a\u{fffd}[2J\u{fffd}\u{fffd}b\u{fffd}"
        );
        assert_eq!(clean_lines("a\x07\n  b\n"), "a\u{fffd}\n  b\n");

        let dir = std::env::temp_dir().join(format!("tuxmousectl-ctrl-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("p.json");
        let name = "evil\x1b]0;x\x07";
        let mut s = sim();
        let (r, o) = run(&mut s, |s, w| export(s, &file, Some(name), Confirm::Yes, w));
        r.unwrap();
        assert!(!o.contains('\x1b') && o.contains("evil\u{fffd}"), "{o}");
        // The file keeps the name as it is.
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(ProfileFile::from_json(&text).unwrap().name, name);
        let (r, o) = run(&mut s, |s, w| import(s, &file, Confirm::Yes, w));
        r.unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert!(!o.contains('\x1b') && o.contains("evil\u{fffd}"), "{o}");
    }

    #[test]
    fn color_without_a_colour_is_an_error() {
        let mut s = sim();
        let before = s.driver.read_config().unwrap();
        for given in ["", ",", " , "] {
            let colors = [given.to_string()];
            let args = LightingArgs {
                effect: "steady",
                speed: None,
                brightness: None,
                colors: &colors,
            };
            let (r, _) = run(&mut s, |s, w| set_lighting(s, &args, Confirm::Yes, w));
            assert!(r.unwrap_err().0.contains("--color"), "{given:?}");
        }
        assert_eq!(s.driver.read_config().unwrap(), before);
    }

    #[test]
    fn export_notes_unread_macros() {
        let dir = std::env::temp_dir().join(format!("tuxmousectl-macro-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("m.json");
        let mut s = simulated(0x002F, true).unwrap();
        let mut cfg = s.driver.read_config().unwrap();
        cfg.macros = vec![tuxmouse_core::model::Macro {
            name: "m".into(),
            events: vec![
                tuxmouse_core::model::MacroEvent::KeyDown(0x04),
                tuxmouse_core::model::MacroEvent::KeyUp(0x04),
            ],
        }];
        cfg.buttons[8] = ButtonAction::Macro {
            slot: 0,
            repeat: tuxmouse_core::model::MacroRepeat::Times(1),
        };
        s.driver.write_config(&cfg).unwrap();
        s.experimental = false;
        s.driver.set_experimental(false);
        let (r, o) = run(&mut s, |s, w| export(s, &file, None, Confirm::Yes, w));
        r.unwrap();
        std::fs::remove_dir_all(&dir).ok();
        assert!(o.contains("macros were not read"), "{o}");
        assert!(o.contains("button 9") && o.contains("runs macro 1"), "{o}");
    }

    #[test]
    fn reset_requires_yes_and_restores() {
        let mut s = sim();
        run(&mut s, |s, w| set_polling(s, "1000", Confirm::Yes, w))
            .0
            .unwrap();
        let (r, _) = run(&mut s, |s, w| reset(s, Confirm::Ask, w));
        assert!(r.unwrap_err().0.contains("--yes"));
        assert_eq!(
            s.driver.read_config().unwrap().polling_rate,
            PollingRate::Hz1000
        );
        let (r, o) = run(&mut s, |s, w| reset(s, Confirm::Yes, w));
        r.unwrap();
        assert!(o.contains("Factory reset done"), "{o}");
        assert_eq!(
            s.driver.read_config().unwrap().polling_rate,
            PollingRate::Hz125
        );
    }
}
