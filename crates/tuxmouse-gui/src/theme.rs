//! Light/Dark override. KDE apps get their colours from a KDE colour scheme:
//! Kirigami's desktop theme reads the scheme named by the application's
//! `KDE_COLOR_SCHEME_PATH` property, and Qt Quick Controls use the
//! application `QPalette`. Forcing Light or Dark therefore sets both: the
//! property (to Breeze Light/Dark) and a palette built from the same scheme.
//! "System" clears both, so the platform theme (Plasma) decides again.

use std::path::{Path, PathBuf};
use tuxmouse_core::store::Theme;

/// Qt `QPalette::ColorGroup` values.
pub const ACTIVE: u8 = 0;
pub const DISABLED: u8 = 1;
pub const INACTIVE: u8 = 2;

/// Qt `QPalette::ColorRole` values used here.
pub mod role {
    pub const WINDOW_TEXT: u8 = 0;
    pub const BUTTON: u8 = 1;
    pub const LIGHT: u8 = 2;
    pub const MIDLIGHT: u8 = 3;
    pub const DARK: u8 = 4;
    pub const MID: u8 = 5;
    pub const TEXT: u8 = 6;
    pub const BRIGHT_TEXT: u8 = 7;
    pub const BUTTON_TEXT: u8 = 8;
    pub const BASE: u8 = 9;
    pub const WINDOW: u8 = 10;
    pub const SHADOW: u8 = 11;
    pub const HIGHLIGHT: u8 = 12;
    pub const HIGHLIGHTED_TEXT: u8 = 13;
    pub const LINK: u8 = 14;
    pub const LINK_VISITED: u8 = 15;
    pub const ALTERNATE_BASE: u8 = 16;
    pub const TOOL_TIP_BASE: u8 = 18;
    pub const TOOL_TIP_TEXT: u8 = 19;
    pub const PLACEHOLDER_TEXT: u8 = 20;
    pub const ACCENT: u8 = 21;
}

/// Minimal Breeze schemes (the keys used here), for systems without
/// `/usr/share/color-schemes`.
const BREEZE_LIGHT: &str = "\
[Colors:Window]
BackgroundNormal=239,240,241
BackgroundAlternate=227,229,231
ForegroundNormal=35,38,41
ForegroundInactive=112,125,138
ForegroundLink=41,128,185
ForegroundVisited=155,89,182
DecorationFocus=61,174,233
DecorationHover=61,174,233
[Colors:View]
BackgroundNormal=255,255,255
BackgroundAlternate=247,247,247
ForegroundNormal=35,38,41
ForegroundInactive=112,125,138
ForegroundLink=41,128,185
ForegroundVisited=155,89,182
DecorationFocus=61,174,233
DecorationHover=61,174,233
[Colors:Button]
BackgroundNormal=252,252,252
BackgroundAlternate=163,212,250
ForegroundNormal=35,38,41
ForegroundInactive=112,125,138
DecorationFocus=61,174,233
DecorationHover=61,174,233
[Colors:Selection]
BackgroundNormal=61,174,233
BackgroundAlternate=163,212,250
ForegroundNormal=255,255,255
ForegroundInactive=112,125,138
[Colors:Tooltip]
BackgroundNormal=247,247,247
ForegroundNormal=35,38,41
[Colors:Header]
BackgroundNormal=222,224,226
BackgroundAlternate=239,240,241
ForegroundNormal=35,38,41
ForegroundInactive=112,125,138
[Colors:Complementary]
BackgroundNormal=42,46,50
ForegroundNormal=252,252,252
";

const BREEZE_DARK: &str = "\
[Colors:Window]
BackgroundNormal=32,35,38
BackgroundAlternate=41,44,48
ForegroundNormal=252,252,252
ForegroundInactive=161,169,177
ForegroundLink=29,153,243
ForegroundVisited=155,89,182
DecorationFocus=61,174,233
DecorationHover=61,174,233
[Colors:View]
BackgroundNormal=20,22,24
BackgroundAlternate=29,31,34
ForegroundNormal=252,252,252
ForegroundInactive=161,169,177
ForegroundLink=29,153,243
ForegroundVisited=155,89,182
DecorationFocus=61,174,233
DecorationHover=61,174,233
[Colors:Button]
BackgroundNormal=41,44,48
BackgroundAlternate=30,87,116
ForegroundNormal=252,252,252
ForegroundInactive=161,169,177
DecorationFocus=61,174,233
DecorationHover=61,174,233
[Colors:Selection]
BackgroundNormal=61,174,233
BackgroundAlternate=30,87,116
ForegroundNormal=252,252,252
ForegroundInactive=161,169,177
[Colors:Tooltip]
BackgroundNormal=41,44,48
ForegroundNormal=252,252,252
[Colors:Header]
BackgroundNormal=41,44,48
BackgroundAlternate=32,35,38
ForegroundNormal=252,252,252
ForegroundInactive=161,169,177
[Colors:Complementary]
BackgroundNormal=32,35,38
ForegroundNormal=252,252,252
";

const SYSTEM_DIRS: &[&str] = &[
    "/usr/share/color-schemes",
    "/usr/local/share/color-schemes",
    "/run/current-system/sw/share/color-schemes",
];

fn scheme_name(t: Theme) -> Option<(&'static str, &'static str)> {
    match t {
        Theme::System => None,
        Theme::Light => Some(("BreezeLight", BREEZE_LIGHT)),
        Theme::Dark => Some(("BreezeDark", BREEZE_DARK)),
    }
}

/// Path of the colour scheme file for a forced theme: the installed Breeze
/// scheme, or the built-in copy written to the cache directory.
pub fn scheme_file(t: Theme) -> Option<PathBuf> {
    let (name, builtin) = scheme_name(t)?;
    let file = format!("{name}.colors");
    let mut dirs: Vec<PathBuf> = std::env::var_os("XDG_DATA_DIRS")
        .map(|v| {
            std::env::split_paths(&v)
                .map(|d| d.join("color-schemes"))
                .collect()
        })
        .unwrap_or_default();
    dirs.extend(SYSTEM_DIRS.iter().map(PathBuf::from));
    if let Some(p) = dirs.iter().map(|d| d.join(&file)).find(|p| p.is_file()) {
        return Some(p);
    }
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".cache")))?
        .join("tuxmouse");
    let path = cache.join(&file);
    let ok = std::fs::create_dir_all(&cache).is_ok()
        && (std::fs::read_to_string(&path).is_ok_and(|s| s == builtin)
            || std::fs::write(&path, builtin).is_ok());
    ok.then_some(path)
}

/// Scheme text for a forced theme (file contents, or the built-in copy).
pub fn scheme_text(t: Theme, file: Option<&Path>) -> Option<String> {
    let (_, builtin) = scheme_name(t)?;
    Some(
        file.and_then(|f| std::fs::read_to_string(f).ok())
            .unwrap_or_else(|| builtin.to_string()),
    )
}

type Rgb = (u8, u8, u8);

/// Reads `key` of `[section]` from a KDE colour scheme ("r,g,b").
fn color(text: &str, section: &str, key: &str) -> Option<Rgb> {
    let header = format!("[{section}]");
    let mut inside = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == header;
            continue;
        }
        if !inside {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if k.trim() != key {
            continue;
        }
        let mut it = v.split(',').map(|p| p.trim().parse::<u8>().ok());
        return Some((it.next()??, it.next()??, it.next()??));
    }
    None
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    let m = |x: u8, y: u8| (f64::from(x) + (f64::from(y) - f64::from(x)) * t).round() as u8;
    (m(a.0, b.0), m(a.1, b.1), m(a.2, b.2))
}

fn pack(c: Rgb) -> u32 {
    (u32::from(c.0) << 16) | (u32::from(c.1) << 8) | u32::from(c.2)
}

/// Palette entries `(group, role, 0xRRGGBB)` for a colour scheme. Returns an
/// empty list if the scheme lacks the basic colours.
pub fn palette(text: &str) -> Vec<(u8, u8, u32)> {
    let get = |s: &str, k: &str| color(text, &format!("Colors:{s}"), k);
    let (Some(win_bg), Some(win_fg), Some(view_bg), Some(view_fg)) = (
        get("Window", "BackgroundNormal"),
        get("Window", "ForegroundNormal"),
        get("View", "BackgroundNormal"),
        get("View", "ForegroundNormal"),
    ) else {
        return Vec::new();
    };
    let btn_bg = get("Button", "BackgroundNormal").unwrap_or(win_bg);
    let btn_fg = get("Button", "ForegroundNormal").unwrap_or(win_fg);
    let sel_bg = get("Selection", "BackgroundNormal").unwrap_or((61, 174, 233));
    let sel_fg = get("Selection", "ForegroundNormal").unwrap_or((255, 255, 255));
    let alt = get("View", "BackgroundAlternate").unwrap_or(view_bg);
    let inactive = get("View", "ForegroundInactive").unwrap_or(mix(view_fg, view_bg, 0.4));
    let link = get("View", "ForegroundLink").unwrap_or(sel_bg);
    let visited = get("View", "ForegroundVisited").unwrap_or(link);
    let tip_bg = get("Tooltip", "BackgroundNormal").unwrap_or(win_bg);
    let tip_fg = get("Tooltip", "ForegroundNormal").unwrap_or(win_fg);
    let dark_scheme = u32::from(win_bg.0) + u32::from(win_bg.1) + u32::from(win_bg.2) < 384;
    let (white, black) = ((255, 255, 255), (0, 0, 0));
    let light = mix(btn_bg, white, if dark_scheme { 0.15 } else { 0.6 });
    let midlight = mix(btn_bg, white, 0.3);
    let dark = mix(btn_bg, black, 0.4);
    let mid = mix(btn_bg, black, 0.2);
    let shadow = mix(btn_bg, black, 0.75);

    let base = [
        (role::WINDOW, win_bg),
        (role::WINDOW_TEXT, win_fg),
        (role::BASE, view_bg),
        (role::ALTERNATE_BASE, alt),
        (role::TEXT, view_fg),
        (role::BUTTON, btn_bg),
        (role::BUTTON_TEXT, btn_fg),
        (role::BRIGHT_TEXT, white),
        (role::HIGHLIGHT, sel_bg),
        (role::HIGHLIGHTED_TEXT, sel_fg),
        (role::LINK, link),
        (role::LINK_VISITED, visited),
        (role::TOOL_TIP_BASE, tip_bg),
        (role::TOOL_TIP_TEXT, tip_fg),
        (role::PLACEHOLDER_TEXT, inactive),
        (role::ACCENT, sel_bg),
        (role::LIGHT, light),
        (role::MIDLIGHT, midlight),
        (role::DARK, dark),
        (role::MID, mid),
        (role::SHADOW, shadow),
    ];
    let mut out = Vec::with_capacity(base.len() * 3);
    for (r, c) in base {
        out.push((ACTIVE, r, pack(c)));
        out.push((INACTIVE, r, pack(c)));
        // Disabled: text faded towards its background, highlight greyed.
        let d = match r {
            role::WINDOW_TEXT | role::BUTTON_TEXT => mix(c, win_bg, 0.55),
            role::TEXT | role::PLACEHOLDER_TEXT => mix(c, view_bg, 0.55),
            role::HIGHLIGHT | role::ACCENT => mix(c, win_bg, 0.6),
            role::HIGHLIGHTED_TEXT => mix(c, win_bg, 0.4),
            _ => c,
        };
        out.push((DISABLED, r, pack(d)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(p: &[(u8, u8, u32)], g: u8, r: u8) -> u32 {
        p.iter().find(|e| e.0 == g && e.1 == r).unwrap().2
    }

    #[test]
    fn builtin_schemes_produce_full_palettes() {
        let light = palette(BREEZE_LIGHT);
        let dark = palette(BREEZE_DARK);
        assert_eq!(find(&light, ACTIVE, role::WINDOW), 0xeff0f1);
        assert_eq!(find(&light, ACTIVE, role::TEXT), 0x232629);
        assert_eq!(find(&dark, ACTIVE, role::WINDOW), 0x202326);
        assert_eq!(find(&dark, ACTIVE, role::BASE), 0x141618);
        assert_eq!(light.len(), dark.len());
        assert!(light.len() >= 21 * 3);
        // Disabled text is dimmer than active text on a dark scheme.
        assert!(find(&dark, DISABLED, role::TEXT) < find(&dark, ACTIVE, role::TEXT));
    }

    #[test]
    fn parsing_is_section_aware() {
        let t = "[Colors:View]\nBackgroundNormal=1,2,3\n[Colors:Window]\nBackgroundNormal=4,5,6\n";
        assert_eq!(
            color(t, "Colors:Window", "BackgroundNormal"),
            Some((4, 5, 6))
        );
        assert_eq!(color(t, "Colors:View", "BackgroundNormal"), Some((1, 2, 3)));
        assert_eq!(color(t, "Colors:Button", "BackgroundNormal"), None);
        assert!(palette("garbage").is_empty());
    }

    #[test]
    fn system_has_no_scheme() {
        assert!(scheme_name(Theme::System).is_none());
        assert!(scheme_text(Theme::System, None).is_none());
        assert!(scheme_text(Theme::Dark, None).unwrap().contains("32,35,38"));
    }
}
