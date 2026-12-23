//! On-disk profile library and application settings.
//!
//! This is plain filesystem I/O on the user's config directory (never on
//! devices). All paths can be injected so tests do not touch the real config.

use crate::profile::{ProfileError, ProfileFile};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {source}")]
    Profile { path: PathBuf, source: ProfileError },
    #[error("{path}: invalid settings file: {message}")]
    Settings { path: PathBuf, message: String },
    #[error(
        "invalid profile name {0:?}: it must contain at least one letter or digit-like character"
    )]
    InvalidName(String),
    #[error("profile {0:?} not found")]
    NotFound(String),
    #[error("a profile named {0:?} already exists")]
    AlreadyExists(String),
    #[error("{path}: not overwritten: {reason}")]
    NotOverwritten { path: PathBuf, reason: String },
}

fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> StoreError + '_ {
    move |source| StoreError::Io {
        path: path.to_path_buf(),
        source,
    }
}

// ---------------------------------------------------------------------------
// Paths
// ---------------------------------------------------------------------------

/// Pure helper: `$XDG_CONFIG_HOME/tuxmouse` (if absolute) else `$HOME/.config/tuxmouse`.
pub fn config_dir_from(xdg_config_home: Option<OsString>, home: Option<OsString>) -> PathBuf {
    if let Some(x) = xdg_config_home
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return x.join("tuxmouse");
    }
    if let Some(h) = home.map(PathBuf::from).filter(|p| p.is_absolute()) {
        return h.join(".config").join("tuxmouse");
    }
    std::env::temp_dir().join("tuxmouse-config")
}

/// The TuxMouse config directory for the current environment.
pub fn config_dir() -> PathBuf {
    config_dir_from(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

/// Writes `bytes` to a temp file next to `path`, fsyncs, then renames over it.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), StoreError> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(dir).map_err(io_err(dir))?;
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".into());
    let existing_perms = fs::metadata(path).ok().map(|m| m.permissions());
    let write_tmp = |tmp: &Path, mut f: fs::File| -> std::io::Result<()> {
        if let Some(perms) = &existing_perms {
            f.set_permissions(perms.clone())?;
        }
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(tmp, path)
    };
    // The temp file is created with O_EXCL (never follows a planted symlink);
    // on a name clash we simply try the next counter value.
    let mut attempts = 0;
    let (tmp, result) = loop {
        let tmp = dir.join(format!(
            ".{file_name}.tmp-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
        {
            Ok(f) => {
                let r = write_tmp(&tmp, f);
                break (tmp, r);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempts < 128 => {
                attempts += 1;
            }
            Err(e) => break (tmp, Err(e)),
        }
    };
    if let Err(e) = result {
        let _ = fs::remove_file(&tmp);
        return Err(StoreError::Io {
            path: path.to_path_buf(),
            source: e,
        });
    }
    // Persist the rename itself (best effort: some filesystems refuse to fsync a directory).
    if let Ok(d) = fs::File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Longest file stem in bytes: leaves room for `.json` and the temp-file
/// decoration within the 255-byte file name limit.
pub const MAX_STEM_BYTES: usize = 200;

/// Cuts `s` to at most `max` bytes on a char boundary.
fn truncate_bytes(s: &str, max: usize) -> &str {
    if s.len() <= max {
        return s;
    }
    let mut end = max;
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

/// Turns a profile name into a safe file stem: path separators and other
/// troublesome characters become `_`, surrounding whitespace/dots are trimmed,
/// and the result is capped at [`MAX_STEM_BYTES`] bytes (on a char boundary).
pub fn sanitize_name(name: &str) -> Result<String, StoreError> {
    let mapped: String = name
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
                '_'
            } else {
                c
            }
        })
        .collect();
    let trimmed = mapped.trim_matches(|c: char| c.is_whitespace() || c == '.');
    let capped = truncate_bytes(trimmed, MAX_STEM_BYTES)
        .trim_end_matches(|c: char| c.is_whitespace() || c == '.')
        .to_string();
    if capped.is_empty() || capped.chars().all(|c| c == '_') {
        return Err(StoreError::InvalidName(name.to_string()));
    }
    Ok(capped)
}

// ---------------------------------------------------------------------------
// Profile library
// ---------------------------------------------------------------------------

/// Summary of a stored profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileEntry {
    pub name: String,
    pub description: String,
    pub model_id: String,
    pub path: PathBuf,
}

/// A directory of `<sanitised name>.json` profile files.
///
/// Names that sanitise to the same file name are the same profile.
#[derive(Debug, Clone)]
pub struct ProfileLibrary {
    dir: PathBuf,
}

impl ProfileLibrary {
    /// Library rooted at `dir` (created lazily on first save).
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        ProfileLibrary { dir: dir.into() }
    }

    /// `<config dir>/profiles`.
    pub fn default_dir() -> PathBuf {
        config_dir().join("profiles")
    }

    /// Library at [`default_dir`](Self::default_dir).
    pub fn open_default() -> Self {
        Self::new(Self::default_dir())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// File that would hold the profile called `name`.
    pub fn path_for(&self, name: &str) -> Result<PathBuf, StoreError> {
        Ok(self.dir.join(format!("{}.json", sanitize_name(name)?)))
    }

    pub fn exists(&self, name: &str) -> bool {
        self.resolve(name).map(|p| p.is_file()).unwrap_or(false)
    }

    /// Finds the file holding the profile called `name`. Normally that is
    /// [`path_for`](Self::path_for), but files copied in by hand may have a
    /// stem that differs from their internal name; those are found by scanning.
    fn resolve(&self, name: &str) -> Result<PathBuf, StoreError> {
        let canon = self.path_for(name)?;
        let want = name.trim();
        let canon_matches = fs::read_to_string(&canon)
            .ok()
            .and_then(|t| ProfileFile::from_json(&t).ok())
            .is_some_and(|p| p.name.trim() == want);
        if canon_matches {
            return Ok(canon);
        }
        if let Some(e) = self.list()?.into_iter().find(|e| e.name.trim() == want) {
            return Ok(e.path);
        }
        Ok(canon)
    }

    /// All readable profiles, sorted by name (case-insensitive). Files that
    /// are not valid profiles are skipped.
    pub fn list(&self) -> Result<Vec<ProfileEntry>, StoreError> {
        let rd = match fs::read_dir(&self.dir) {
            Ok(rd) => rd,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => {
                return Err(StoreError::Io {
                    path: self.dir.clone(),
                    source: e,
                });
            }
        };
        let mut out = Vec::new();
        for ent in rd.flatten() {
            let path = ent.path();
            if path.extension().and_then(|e| e.to_str()) != Some("json") || !path.is_file() {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(p) = ProfileFile::from_json(&text) else {
                continue;
            };
            out.push(ProfileEntry {
                name: p.name,
                description: p.description,
                model_id: p.model_id,
                path,
            });
        }
        out.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.path.cmp(&b.path))
        });
        Ok(out)
    }

    pub fn load(&self, name: &str) -> Result<ProfileFile, StoreError> {
        let path = self.resolve(name)?;
        self.load_path(&path, name)
    }

    fn load_path(&self, path: &Path, name: &str) -> Result<ProfileFile, StoreError> {
        let text = match fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(StoreError::NotFound(name.to_string()));
            }
            Err(e) => {
                return Err(StoreError::Io {
                    path: path.to_path_buf(),
                    source: e,
                });
            }
        };
        ProfileFile::from_json(&text).map_err(|source| StoreError::Profile {
            path: path.to_path_buf(),
            source,
        })
    }

    /// Saves (creating or overwriting) the profile under its own `name`, in the
    /// file that already holds that name if there is one. A file that is not a
    /// readable profile, or holds a different profile, is left alone.
    pub fn save(&self, profile: &ProfileFile) -> Result<PathBuf, StoreError> {
        let path = self.resolve(&profile.name)?;
        check_replaceable(&path, &profile.name)?;
        write_profile(&path, profile)?;
        Ok(path)
    }

    /// Renames a profile. Fails if `new_name` is taken by a different profile.
    pub fn rename(&self, old: &str, new: &str) -> Result<(), StoreError> {
        let old_path = self.resolve(old)?;
        let mut p = self.load_path(&old_path, old)?;
        let new_path = self.resolve(new)?;
        if old_path != new_path && new_path.exists() {
            return Err(StoreError::AlreadyExists(new.to_string()));
        }
        p.name = new.trim().to_string();
        // Not `save`: the old and new names may share a file.
        write_profile(&new_path, &p)?;
        if old_path != new_path {
            fs::remove_file(&old_path).map_err(io_err(&old_path))?;
        }
        Ok(())
    }

    /// Copies a profile under a new name. Fails if the new name is taken.
    pub fn duplicate(&self, name: &str, new_name: &str) -> Result<ProfileFile, StoreError> {
        let mut p = self.load(name)?;
        if self.resolve(new_name)?.exists() {
            return Err(StoreError::AlreadyExists(new_name.to_string()));
        }
        p.name = new_name.trim().to_string();
        self.save(&p)?;
        Ok(p)
    }

    pub fn delete(&self, name: &str) -> Result<(), StoreError> {
        let path = self.resolve(name)?;
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                Err(StoreError::NotFound(name.to_string()))
            }
            Err(e) => Err(StoreError::Io { path, source: e }),
        }
    }

    /// Imports a profile file. If its name is already used, " (2)", " (3)", ...
    /// is appended. Returns the stored profile.
    pub fn import(&self, path: &Path) -> Result<ProfileFile, StoreError> {
        let text = fs::read_to_string(path).map_err(io_err(path))?;
        let mut p = ProfileFile::from_json(&text).map_err(|source| StoreError::Profile {
            path: path.to_path_buf(),
            source,
        })?;
        let base = p.name.trim().to_string();
        sanitize_name(&base)?;
        let taken: HashSet<String> = self
            .list()?
            .into_iter()
            .map(|e| e.name.trim().to_string())
            .collect();
        let mut candidate = base.clone();
        let mut n = 2;
        // Shorten the base so that the suffix survives sanitisation's length cap
        // (otherwise every candidate would map to the same file).
        let short = truncate_bytes(&base, MAX_STEM_BYTES - 16).trim_end();
        while taken.contains(&candidate) || self.path_for(&candidate)?.exists() {
            if n > 10_000 {
                return Err(StoreError::AlreadyExists(base));
            }
            candidate = format!("{short} ({n})");
            n += 1;
        }
        p.name = candidate;
        self.save(&p)?;
        Ok(p)
    }

    /// Writes the named profile to an arbitrary path.
    pub fn export(&self, name: &str, path: &Path) -> Result<(), StoreError> {
        let p = self.load(name)?;
        atomic_write(path, p.to_json_pretty().as_bytes())
    }
}

fn write_profile(path: &Path, profile: &ProfileFile) -> Result<(), StoreError> {
    atomic_write(path, profile.to_json_pretty().as_bytes())
}

/// Fails unless `path` is free or holds a profile that is the same as `name`.
fn check_replaceable(path: &Path, name: &str) -> Result<(), StoreError> {
    let refuse = |reason: String| {
        Err(StoreError::NotOverwritten {
            path: path.to_path_buf(),
            reason,
        })
    };
    let text = match fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return refuse(format!("the existing file cannot be read ({e})")),
    };
    match ProfileFile::from_json(&text) {
        Ok(p) if sanitize_name(&p.name).ok() == sanitize_name(name).ok() => Ok(()),
        Ok(p) => refuse(format!("it holds a different profile, {:?}", p.name)),
        Err(e) => refuse(format!("the existing file is not a valid profile ({e})")),
    }
}

// ---------------------------------------------------------------------------
// Application settings
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// "When this application is focused, apply that profile."
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppRule {
    /// Case-insensitive pattern for the application id (`*` = any run of
    /// characters, `?` = one character), e.g. `*firefox*`.
    pub app_id_pattern: String,
    pub profile_name: String,
}

impl AppRule {
    pub fn matches(&self, app_id: &str) -> bool {
        glob_match_ci(&self.app_id_pattern, app_id)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: Theme,
    pub experimental_features: bool,
    pub app_rules: Vec<AppRule>,
    pub default_profile: Option<String>,
    /// GUI: closing the window hides it to the system tray (default on).
    pub close_to_tray: bool,
    /// GUI: the one-time "still running in the tray" notice was shown.
    pub tray_notice_shown: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            experimental_features: false,
            app_rules: Vec::new(),
            default_profile: None,
            close_to_tray: true,
            tray_notice_shown: false,
        }
    }
}

impl AppSettings {
    /// `<config dir>/settings.json`.
    pub fn default_path() -> PathBuf {
        config_dir().join("settings.json")
    }

    /// Loads settings; a missing file yields the defaults.
    pub fn load(path: &Path) -> Result<Self, StoreError> {
        match fs::read_to_string(path) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| StoreError::Settings {
                path: path.to_path_buf(),
                message: e.to_string(),
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(StoreError::Io {
                path: path.to_path_buf(),
                source: e,
            }),
        }
    }

    /// Writes the settings. An existing file that does not parse is first kept
    /// as `<name>.bad` (`.bad-2`, ...).
    pub fn save(&self, path: &Path) -> Result<(), StoreError> {
        preserve_unparseable(path)?;
        let json =
            serde_json::to_string_pretty(self).expect("settings serialisation is infallible");
        atomic_write(path, json.as_bytes())
    }

    pub fn load_default() -> Result<Self, StoreError> {
        Self::load(&Self::default_path())
    }

    pub fn save_default(&self) -> Result<(), StoreError> {
        self.save(&Self::default_path())
    }

    /// First rule whose pattern matches `app_id`.
    pub fn match_app_rule(&self, app_id: &str) -> Option<&AppRule> {
        self.app_rules.iter().find(|r| r.matches(app_id))
    }
}

/// Copies a settings file that does not parse to a new name next to it.
fn preserve_unparseable(path: &Path) -> Result<(), StoreError> {
    let old = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(io_err(path)(e)),
    };
    if serde_json::from_slice::<AppSettings>(&old).is_ok() {
        return Ok(());
    }
    let perms = fs::metadata(path).map_err(io_err(path))?.permissions();
    for n in 1..=1000 {
        let mut name = path.as_os_str().to_owned();
        name.push(if n == 1 {
            ".bad".to_string()
        } else {
            format!(".bad-{n}")
        });
        let backup = PathBuf::from(name);
        // `create_new` never clobbers an earlier copy.
        let mut f = match fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&backup)
        {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(io_err(&backup)(e)),
        };
        return f
            .set_permissions(perms)
            .and_then(|()| f.write_all(&old))
            .and_then(|()| f.sync_all())
            .map_err(|e| {
                let _ = fs::remove_file(&backup);
                io_err(&backup)(e)
            });
    }
    Err(StoreError::Settings {
        path: path.to_path_buf(),
        message: "not overwritten: too many .bad copies already exist".into(),
    })
}

/// Case-insensitive wildcard match: `*` matches any run (including empty),
/// `?` matches exactly one character. An empty pattern matches nothing.
pub fn glob_match_ci(pattern: &str, text: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    let p: Vec<char> = pattern.chars().flat_map(char::to_lowercase).collect();
    let t: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let (mut pi, mut ti) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while ti < t.len() {
        if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::tests::sample_config;

    /// Unique scratch dir under the system temp dir, removed on drop.
    struct Scratch(PathBuf);
    impl Scratch {
        fn new(tag: &str) -> Self {
            static N: AtomicU64 = AtomicU64::new(0);
            let p = std::env::temp_dir().join(format!(
                "tuxmouse-core-test-{}-{}-{tag}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(&p).unwrap();
            Scratch(p)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn prof(name: &str) -> ProfileFile {
        ProfileFile::new(name, "desc", "m811", sample_config())
    }

    #[test]
    fn config_dir_resolution() {
        let o = |s: &str| Some(OsString::from(s));
        assert_eq!(
            config_dir_from(o("/x/cfg"), o("/home/u")),
            PathBuf::from("/x/cfg/tuxmouse")
        );
        assert_eq!(
            config_dir_from(None, o("/home/u")),
            PathBuf::from("/home/u/.config/tuxmouse")
        );
        assert_eq!(
            config_dir_from(o(""), o("/home/u")),
            PathBuf::from("/home/u/.config/tuxmouse")
        );
        assert_eq!(
            config_dir_from(o("relative"), o("/home/u")),
            PathBuf::from("/home/u/.config/tuxmouse")
        );
        assert!(config_dir_from(None, None).ends_with("tuxmouse-config"));
    }

    #[test]
    fn sanitise() {
        assert_eq!(sanitize_name("  FPS / Game: 1 ").unwrap(), "FPS _ Game_ 1");
        assert_eq!(sanitize_name("../../etc/passwd").unwrap(), "_.._etc_passwd");
        assert_eq!(sanitize_name("Büro ✓").unwrap(), "Büro ✓");
        assert!(sanitize_name("").is_err());
        assert!(sanitize_name("   ").is_err());
        assert!(sanitize_name("...").is_err());
        assert!(sanitize_name("///").is_err());
        assert_eq!(
            sanitize_name(&"a".repeat(300)).unwrap().len(),
            MAX_STEM_BYTES
        );
        let multi = sanitize_name(&"✓".repeat(100)).unwrap();
        assert!(multi.len() <= MAX_STEM_BYTES && multi.chars().all(|c| c == '✓'));
        assert!(
            !sanitize_name("a/b\\c\0d")
                .unwrap()
                .contains(['/', '\\', '\0'])
        );
    }

    #[test]
    fn save_load_list() {
        let s = Scratch::new("list");
        let lib = ProfileLibrary::new(s.path().join("sub/profiles"));
        assert!(lib.list().unwrap().is_empty());
        lib.save(&prof("beta")).unwrap();
        lib.save(&prof("Alpha")).unwrap();
        let names: Vec<_> = lib.list().unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["Alpha", "beta"]);
        assert_eq!(lib.load("beta").unwrap(), prof("beta"));
        assert!(matches!(lib.load("nope"), Err(StoreError::NotFound(_))));
        assert!(matches!(lib.load("/"), Err(StoreError::InvalidName(_))));
        // overwrite
        let mut p = prof("beta");
        p.description = "changed".into();
        lib.save(&p).unwrap();
        assert_eq!(lib.load("beta").unwrap().description, "changed");
        // no temp files left behind, junk files ignored by list
        fs::write(lib.dir().join("junk.json"), "{ nope").unwrap();
        fs::write(lib.dir().join("note.txt"), "hi").unwrap();
        assert_eq!(lib.list().unwrap().len(), 2);
        let leftovers = fs::read_dir(lib.dir())
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .count();
        assert_eq!(leftovers, 0);
    }

    #[test]
    fn unsafe_name_stays_inside_dir() {
        let s = Scratch::new("trav");
        let lib = ProfileLibrary::new(s.path().join("p"));
        let path = lib.save(&prof("../../evil")).unwrap();
        assert_eq!(path.parent().unwrap(), lib.dir());
        assert_eq!(lib.load("../../evil").unwrap().name, "../../evil");
    }

    #[test]
    fn rename_duplicate_delete() {
        let s = Scratch::new("rdd");
        let lib = ProfileLibrary::new(s.path());
        lib.save(&prof("one")).unwrap();
        lib.rename("one", "two").unwrap();
        assert!(!lib.exists("one"));
        assert_eq!(lib.load("two").unwrap().name, "two");

        let d = lib.duplicate("two", "three").unwrap();
        assert_eq!(d.name, "three");
        assert!(lib.exists("two") && lib.exists("three"));
        assert!(matches!(
            lib.duplicate("two", "three"),
            Err(StoreError::AlreadyExists(_))
        ));
        assert!(matches!(
            lib.rename("two", "three"),
            Err(StoreError::AlreadyExists(_))
        ));
        assert!(matches!(
            lib.rename("zzz", "y"),
            Err(StoreError::NotFound(_))
        ));
        // same-file rename (case/whitespace) just updates the name
        lib.rename("three", " three ").unwrap();
        assert_eq!(lib.load("three").unwrap().name, "three");

        lib.delete("two").unwrap();
        assert!(matches!(lib.delete("two"), Err(StoreError::NotFound(_))));
        assert_eq!(lib.list().unwrap().len(), 1);
    }

    #[test]
    fn import_export() {
        let s = Scratch::new("ie");
        let lib = ProfileLibrary::new(s.path().join("lib"));
        lib.save(&prof("gaming")).unwrap();
        let out = s.path().join("exported.json");
        lib.export("gaming", &out).unwrap();
        assert_eq!(
            ProfileFile::from_json(&fs::read_to_string(&out).unwrap()).unwrap(),
            prof("gaming")
        );

        // Importing a clashing name gets a numeric suffix.
        let a = lib.import(&out).unwrap();
        assert_eq!(a.name, "gaming (2)");
        let b = lib.import(&out).unwrap();
        assert_eq!(b.name, "gaming (3)");
        assert_eq!(lib.list().unwrap().len(), 3);

        let bad = s.path().join("bad.json");
        fs::write(&bad, r#"{"format":"other","version":1}"#).unwrap();
        assert!(matches!(lib.import(&bad), Err(StoreError::Profile { .. })));
        assert!(matches!(
            lib.import(&s.path().join("missing.json")),
            Err(StoreError::Io { .. })
        ));
        assert!(matches!(
            lib.export("nope", &out),
            Err(StoreError::NotFound(_))
        ));
    }

    #[test]
    fn long_names_import_terminates_and_save_works() {
        let s = Scratch::new("long");
        let lib = ProfileLibrary::new(s.path().join("lib"));
        for name in ["a".repeat(120), "a".repeat(300), "✓".repeat(100)] {
            lib.save(&prof(&name)).unwrap();
            let out = s.path().join("x.json");
            atomic_write(&out, prof(&name).to_json_pretty().as_bytes()).unwrap();
            let a = lib.import(&out).unwrap();
            let b = lib.import(&out).unwrap();
            assert_ne!(a.name, b.name);
            assert!(a.name.ends_with("(2)") && b.name.ends_with("(3)"));
            assert_eq!(lib.load(&b.name).unwrap().name, b.name);
        }
        assert_eq!(lib.list().unwrap().len(), 9);
    }

    #[test]
    fn files_with_mismatched_stem_are_reachable() {
        let s = Scratch::new("stem");
        let lib = ProfileLibrary::new(s.path());
        fs::write(s.path().join("foo.json"), prof("Bar").to_json_pretty()).unwrap();
        assert!(lib.exists("Bar"));
        assert_eq!(lib.load("Bar").unwrap().name, "Bar");
        lib.rename("Bar", "Baz").unwrap();
        assert!(!s.path().join("foo.json").exists());
        assert_eq!(lib.load("Baz").unwrap().name, "Baz");
        fs::write(s.path().join("odd.json"), prof("Qux").to_json_pretty()).unwrap();
        lib.delete("Qux").unwrap();
        assert!(!s.path().join("odd.json").exists());
    }

    #[test]
    #[cfg(unix)]
    fn atomic_write_keeps_mode_and_ignores_symlinked_tmp() {
        use std::os::unix::fs::PermissionsExt;
        let s = Scratch::new("aw");
        let f = s.path().join("f.json");
        fs::write(&f, "old").unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o600)).unwrap();
        atomic_write(&f, b"new").unwrap();
        assert_eq!(fs::read(&f).unwrap(), b"new");
        assert_eq!(
            fs::metadata(&f).unwrap().permissions().mode() & 0o777,
            0o600
        );
        // A pre-planted symlink at a predictable temp name is not followed.
        let victim = s.path().join("victim");
        fs::write(&victim, "keep").unwrap();
        for n in 0..64 {
            let _ = std::os::unix::fs::symlink(
                &victim,
                s.path()
                    .join(format!(".g.json.tmp-{}-{n}", std::process::id())),
            );
        }
        atomic_write(&s.path().join("g.json"), b"data").unwrap();
        assert_eq!(fs::read(&victim).unwrap(), b"keep");
    }

    #[test]
    fn glob() {
        assert!(glob_match_ci("firefox", "FireFox"));
        assert!(glob_match_ci("*firefox*", "org.mozilla.Firefox.desktop"));
        assert!(glob_match_ci("org.mozilla.*", "org.mozilla.firefox"));
        assert!(glob_match_ci("a?c", "abc"));
        assert!(!glob_match_ci("a?c", "ac"));
        assert!(glob_match_ci("*", ""));
        // A literal '*' in the text must not consume the wildcard.
        assert!(glob_match_ci("*b", "*ab"));
        assert!(glob_match_ci("a*b*c", "aXXbYYc"));
        assert!(!glob_match_ci("a*b*c", "aXXbYY"));
        assert!(glob_match_ci("**x", "x"));
        assert!(!glob_match_ci("firefox", "firefox2"));
        assert!(!glob_match_ci("", ""));
        assert!(!glob_match_ci("", "x"));
        assert!(glob_match_ci("*.steam*", "steam_app_730.steam.x"));
    }

    #[test]
    fn app_rule_matching_first_wins() {
        let s = AppSettings {
            app_rules: vec![
                AppRule {
                    app_id_pattern: "steam_app_*".into(),
                    profile_name: "Games".into(),
                },
                AppRule {
                    app_id_pattern: "*".into(),
                    profile_name: "Any".into(),
                },
            ],
            ..Default::default()
        };
        assert_eq!(
            s.match_app_rule("Steam_App_730").unwrap().profile_name,
            "Games"
        );
        assert_eq!(s.match_app_rule("gimp").unwrap().profile_name, "Any");
        assert!(AppSettings::default().match_app_rule("gimp").is_none());
    }

    #[test]
    fn settings_roundtrip_and_defaults() {
        let s = Scratch::new("set");
        let path = s.path().join("cfg/settings.json");
        assert_eq!(AppSettings::load(&path).unwrap(), AppSettings::default());
        assert_eq!(AppSettings::default().theme, Theme::System);

        let cfg = AppSettings {
            theme: Theme::Dark,
            experimental_features: true,
            app_rules: vec![AppRule {
                app_id_pattern: "*game*".into(),
                profile_name: "FPS".into(),
            }],
            default_profile: Some("Main".into()),
            ..Default::default()
        };
        cfg.save(&path).unwrap();
        assert_eq!(AppSettings::load(&path).unwrap(), cfg);
        assert!(
            fs::read_to_string(&path)
                .unwrap()
                .contains("\"theme\": \"dark\"")
        );

        // Partial / older files fill in defaults.
        fs::write(&path, r#"{"theme":"light"}"#).unwrap();
        let p = AppSettings::load(&path).unwrap();
        assert_eq!(p.theme, Theme::Light);
        assert!(!p.experimental_features && p.app_rules.is_empty() && p.default_profile.is_none());
        // Older files (before the tray settings) keep running in the tray.
        assert!(p.close_to_tray && !p.tray_notice_shown);
        fs::write(&path, r#"{"close_to_tray":false,"tray_notice_shown":true}"#).unwrap();
        let p = AppSettings::load(&path).unwrap();
        assert!(!p.close_to_tray && p.tray_notice_shown);

        fs::write(&path, r#"{"theme":"purple"}"#).unwrap();
        assert!(matches!(
            AppSettings::load(&path),
            Err(StoreError::Settings { .. })
        ));
    }

    #[test]
    fn save_refuses_to_clobber_other_files() {
        let s = Scratch::new("clob");
        let lib = ProfileLibrary::new(s.path());
        for (file, content) in [
            ("broken", "{ nope".to_string()),
            ("foo", prof("Bar").to_json_pretty()),
        ] {
            let path = s.path().join(format!("{file}.json"));
            fs::write(&path, &content).unwrap();
            assert!(matches!(
                lib.save(&prof(file)),
                Err(StoreError::NotOverwritten { .. })
            ));
            assert_eq!(fs::read_to_string(&path).unwrap(), content);
        }
        fs::create_dir(s.path().join("dir.json")).unwrap();
        assert!(matches!(
            lib.save(&prof("dir")),
            Err(StoreError::NotOverwritten { .. })
        ));
        // Names that sanitise alike are still the same profile.
        lib.save(&prof("a_b")).unwrap();
        lib.save(&prof("a/b")).unwrap();
        assert_eq!(lib.load("a/b").unwrap().name, "a/b");
    }

    #[test]
    fn save_updates_the_file_that_holds_the_name() {
        let s = Scratch::new("upd");
        let lib = ProfileLibrary::new(s.path());
        let foo = s.path().join("foo.json");
        fs::write(&foo, prof("Bar").to_json_pretty()).unwrap();
        let mut p = prof("Bar");
        p.description = "changed".into();
        assert_eq!(lib.save(&p).unwrap(), foo);
        assert!(!s.path().join("Bar.json").exists());
        assert_eq!(lib.load("Bar").unwrap(), p);
        // Renaming to itself must not touch an unrelated `Bar.json`.
        fs::write(s.path().join("Bar.json"), "{ nope").unwrap();
        lib.rename("Bar", " Bar ").unwrap();
        assert_eq!(
            fs::read_to_string(s.path().join("Bar.json")).unwrap(),
            "{ nope"
        );
        assert_eq!(lib.load("Bar").unwrap(), p);
    }

    #[test]
    fn name_clashes_are_found_in_differently_named_files() {
        let s = Scratch::new("clash");
        let lib = ProfileLibrary::new(s.path().join("lib"));
        lib.save(&prof("one")).unwrap();
        fs::write(lib.dir().join("foo.json"), prof("Bar").to_json_pretty()).unwrap();
        assert!(matches!(
            lib.rename("one", "Bar"),
            Err(StoreError::AlreadyExists(_))
        ));
        assert!(matches!(
            lib.duplicate("one", "Bar"),
            Err(StoreError::AlreadyExists(_))
        ));
        let src = s.path().join("in.json");
        fs::write(&src, prof("Bar").to_json_pretty()).unwrap();
        assert_eq!(lib.import(&src).unwrap().name, "Bar (2)");
        // Case change still works.
        lib.rename("Bar", "BAR").unwrap();
        assert!(!lib.dir().join("foo.json").exists());
        assert_eq!(lib.load("BAR").unwrap().name, "BAR");
    }

    #[test]
    fn saving_settings_preserves_an_unparseable_file() {
        let s = Scratch::new("bad");
        let path = s.path().join("settings.json");
        let bad = |n: &str| s.path().join(format!("settings.json{n}"));
        fs::write(&path, "{ first").unwrap();
        AppSettings::default().save(&path).unwrap();
        fs::write(&path, [0xff, 0xfe]).unwrap();
        AppSettings::default().save(&path).unwrap();
        assert_eq!(fs::read(bad(".bad")).unwrap(), b"{ first");
        assert_eq!(fs::read(bad(".bad-2")).unwrap(), [0xff, 0xfe]);
        assert_eq!(AppSettings::load(&path).unwrap(), AppSettings::default());
        // A good file is not copied.
        AppSettings::default().save(&path).unwrap();
        assert!(!bad(".bad-3").exists());
    }
}
