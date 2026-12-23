//! Persistent settings and the profile library. Thin GUI-side wrappers over
//! `tuxmouse_core::store` so the GUI and `tuxmousectl` share the same files
//! (`$XDG_CONFIG_HOME/tuxmouse/settings.json` and `.../profiles/*.json`).

use std::path::Path;
pub use tuxmouse_core::profile::ProfileFile as StoredProfile;
use tuxmouse_core::store::{self, ProfileLibrary, StoreError};
pub use tuxmouse_core::store::{AppRule, AppSettings as GuiSettings};

pub fn load_settings() -> GuiSettings {
    GuiSettings::load_default().unwrap_or_else(|e| {
        log::warn!("settings: {e}; using defaults");
        GuiSettings::default()
    })
}

pub fn save_settings(s: &GuiSettings) -> Result<(), String> {
    let path = GuiSettings::default_path().ok_or_else(|| StoreError::NoConfigDir.to_string())?;
    save_to(s, &path)
}

fn save_to(s: &GuiSettings, path: &Path) -> Result<(), String> {
    s.save(path).map_err(|e| e.to_string())
}

fn library() -> Result<ProfileLibrary, String> {
    ProfileLibrary::open_default().map_err(|e| e.to_string())
}

pub fn load_profiles() -> Vec<StoredProfile> {
    match library().and_then(|l| l.profiles().map_err(|e| e.to_string())) {
        // A hand-written name that no file name can stand for cannot be acted on.
        Ok(profiles) => profiles
            .into_iter()
            .filter(|p| store::sanitize_name(&p.name).is_ok())
            .collect(),
        Err(e) => {
            log::warn!("profile library: {e}");
            Vec::new()
        }
    }
}

pub fn save_profile(p: &StoredProfile) -> Result<(), String> {
    library()?.save(p).map(|_| ()).map_err(|e| e.to_string())
}

pub fn delete_profile(name: &str) -> Result<(), String> {
    library()?.delete(name).map_err(|e| e.to_string())
}

pub fn rename_profile(old: &str, new: &str) -> Result<(), String> {
    library()?.rename(old, new).map_err(|e| e.to_string())
}

pub fn export_profile(name: &str, path: &Path) -> Result<(), String> {
    library()?.export(name, path).map_err(|e| e.to_string())
}

pub fn import_profile(path: &Path) -> Result<StoredProfile, String> {
    library()?.import(path).map_err(|e| e.to_string())
}

/// Drops the settings that refer to a deleted profile.
pub fn forget_profile(s: &mut GuiSettings, name: &str) {
    if s.default_profile.as_deref() == Some(name) {
        s.default_profile = None;
    }
    s.app_rules.retain(|r| r.profile_name != name);
}

/// Two names that map to the same file are the same profile.
fn same(a: &str, b: &str) -> bool {
    match (store::sanitize_name(a), store::sanitize_name(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Returns `base`, or `base (2)`, `base (3)`… so it does not clash with `taken`.
pub fn unique_name(base: &str, taken: &[String]) -> String {
    let clash = |n: &str| taken.iter().any(|t| same(t, n));
    if !clash(base) {
        return base.to_string();
    }
    (2..)
        .map(|i| format!("{base} ({i})"))
        .find(|n| !clash(n))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_names() {
        let taken = vec!["Game".to_string(), "Game (2)".to_string()];
        assert_eq!(unique_name("Game", &taken), "Game (3)");
        assert_eq!(unique_name("Work", &taken), "Work");
        assert!(!unique_name("Game!", &["Game".to_string()]).is_empty());
    }

    #[test]
    fn deleting_a_profile_forgets_references_to_it() {
        let rule = |profile: &str| AppRule {
            app_id_pattern: "app".into(),
            profile_name: profile.into(),
        };
        let mut s = GuiSettings {
            default_profile: Some("Game".into()),
            app_rules: vec![rule("Game"), rule("Work"), rule("Game")],
            ..Default::default()
        };
        forget_profile(&mut s, "Game");
        assert_eq!(s.default_profile, None);
        assert_eq!(s.app_rules, vec![rule("Work")]);
        s.default_profile = Some("Work".into());
        forget_profile(&mut s, "Game");
        assert_eq!(s.default_profile.as_deref(), Some("Work"));
    }

    #[test]
    fn save_failures_are_returned() {
        let dir =
            std::env::temp_dir().join(format!("tuxmouse-settings-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("file");
        std::fs::write(&file, b"").unwrap();
        let s = GuiSettings::default();
        assert!(save_to(&s, &dir.join("settings.json")).is_ok());
        // The parent is a regular file.
        assert!(save_to(&s, &file.join("settings.json")).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
