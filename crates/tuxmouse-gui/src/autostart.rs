//! "Start on login": an XDG Autostart entry,
//! `$XDG_CONFIG_HOME/autostart/io.github.tuxmouse.TuxMouse.desktop`.
//! Its presence *is* the setting, so it stays in sync when the user deletes
//! the file or toggles it in the desktop's autostart settings.
//!
//! Every function takes the directory explicitly; tests never touch the
//! real config directory.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

pub const FILE_NAME: &str = "io.github.tuxmouse.TuxMouse.desktop";
/// Program name when it is installed in `$PATH`.
pub const PROGRAM: &str = "tuxmouse";
pub const MINIMIZED_FLAG: &str = "--minimized";

/// `$XDG_CONFIG_HOME/autostart` (if absolute) else `$HOME/.config/autostart`.
pub fn dir_from(xdg_config_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    if let Some(x) = xdg_config_home
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    {
        return Some(x.join("autostart"));
    }
    home.map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .map(|h| h.join(".config").join("autostart"))
}

/// The autostart directory of the current environment.
pub fn dir() -> Option<PathBuf> {
    dir_from(
        std::env::var_os("XDG_CONFIG_HOME"),
        std::env::var_os("HOME"),
    )
}

pub fn file_in(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

/// Quotes an `Exec` argument per the Desktop Entry spec when needed.
fn quote_arg(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-+,:@=".contains(c));
    if plain {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    // The value is also a desktop-file string, whose escape rules apply
    // first: every backslash of the quoted argument is doubled again (the
    // spec: four backslashes in the file are one literal backslash).
    // `%` is a field code in Exec: escape it as `%%`.
    out.replace('\\', "\\\\").replace('%', "%%")
}

/// After a package upgrade `current_exe` reports the replaced binary as
/// "… (deleted)"; a file really named like that is left alone.
fn strip_deleted(exe: &Path) -> &Path {
    if exe.exists() {
        return exe;
    }
    exe.as_os_str()
        .as_bytes()
        .strip_suffix(b" (deleted)")
        .map_or(exe, |b| Path::new(OsStr::from_bytes(b)))
}

/// The program part of `Exec`: `tuxmouse` when `$PATH` finds the running
/// binary under that name, else the binary's absolute path.
pub fn program_for(exe: Option<&Path>, path_var: Option<&OsStr>) -> String {
    let Some(exe) = exe else {
        return PROGRAM.to_string();
    };
    let exe = strip_deleted(exe);
    let canon = |p: &Path| fs::canonicalize(p).ok();
    let me = canon(exe);
    let in_path = path_var.is_some_and(|pv| {
        std::env::split_paths(pv).any(|d| {
            let cand = d.join(PROGRAM);
            cand.is_file() && me.is_some() && canon(&cand) == me
        })
    });
    if in_path {
        PROGRAM.to_string()
    } else {
        quote_arg(&exe.to_string_lossy())
    }
}

/// The program for the running binary in the current environment.
pub fn current_program() -> String {
    let exe = std::env::current_exe().ok();
    let path = std::env::var_os("PATH");
    program_for(exe.as_deref(), path.as_deref())
}

/// Content of the autostart entry.
pub fn desktop_entry(program: &str, minimized: bool) -> String {
    let exec = if minimized {
        format!("{program} {MINIMIZED_FLAG}")
    } else {
        program.to_string()
    };
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=TuxMouse\n\
         GenericName=Mouse Configuration\n\
         Comment=Shows the mouse battery in the system tray\n\
         Exec={exec}\n\
         Icon=io.github.tuxmouse.TuxMouse\n\
         Terminal=false\n\
         Categories=Settings;HardwareSettings;\n\
         X-GNOME-Autostart-enabled=true\n\
         X-KDE-autostart-phase=2\n"
    )
}

/// What the entry in `dir` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Status {
    /// The file exists and is not disabled (`Hidden=true` or
    /// `X-GNOME-Autostart-enabled=false`).
    pub enabled: bool,
    /// Its `Exec` line passes `--minimized`.
    pub minimized: bool,
}

pub fn status_in(dir: &Path) -> Status {
    let Ok(text) = fs::read_to_string(file_in(dir)) else {
        return Status::default();
    };
    let mut st = Status {
        enabled: true,
        minimized: false,
    };
    for line in text.lines().map(str::trim) {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        match (k.trim(), v.trim()) {
            ("Hidden", "true") | ("X-GNOME-Autostart-enabled", "false") => st.enabled = false,
            ("Exec", exec) => {
                st.minimized = exec.split_whitespace().any(|a| a == MINIMIZED_FLAG);
            }
            _ => {}
        }
    }
    st
}

/// Creates (or rewrites) or removes the entry in `dir`.
pub fn set_in(dir: &Path, enabled: bool, program: &str, minimized: bool) -> io::Result<()> {
    let file = file_in(dir);
    if enabled {
        tuxmouse_core::store::atomic_write(&file, desktop_entry(program, minimized).as_bytes())
            .map_err(|e| io::Error::other(e.to_string()))
    } else {
        match fs::remove_file(&file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// A fresh `XDG_CONFIG_HOME` under the temp dir (removed on drop).
    struct TempConfig(PathBuf);
    impl TempConfig {
        fn new() -> Self {
            static N: AtomicU32 = AtomicU32::new(0);
            let p = std::env::temp_dir().join(format!(
                "tuxmouse-autostart-test-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            TempConfig(p)
        }
    }
    impl Drop for TempConfig {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn dir_honours_xdg_config_home() {
        assert_eq!(
            dir_from(Some("/x/cfg".into()), Some("/home/u".into())),
            Some(PathBuf::from("/x/cfg/autostart"))
        );
        // Relative XDG_CONFIG_HOME is ignored per the spec.
        assert_eq!(
            dir_from(Some("rel".into()), Some("/home/u".into())),
            Some(PathBuf::from("/home/u/.config/autostart"))
        );
        assert_eq!(dir_from(None, None), None);
    }

    #[test]
    fn entry_content() {
        let e = desktop_entry("tuxmouse", true);
        assert!(e.starts_with("[Desktop Entry]\n"));
        for line in [
            "Type=Application",
            "Exec=tuxmouse --minimized",
            "Icon=io.github.tuxmouse.TuxMouse",
            "X-GNOME-Autostart-enabled=true",
            "X-KDE-autostart-phase=2",
        ] {
            assert!(e.lines().any(|l| l == line), "missing {line}:\n{e}");
        }
        assert!(desktop_entry("tuxmouse", false).contains("\nExec=tuxmouse\n"));
    }

    #[test]
    fn program_falls_back_to_absolute_path() {
        let t = TempConfig::new();
        let bin = t.0.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let exe = bin.join(PROGRAM);
        fs::write(&exe, b"#!/bin/sh\n").unwrap();
        // In PATH under its own name: bare program name.
        assert_eq!(program_for(Some(&exe), Some(bin.as_os_str())), "tuxmouse");
        // Not in PATH: absolute path.
        let other = t.0.join("other dir");
        fs::create_dir_all(&other).unwrap();
        let exe2 = other.join(PROGRAM);
        fs::write(&exe2, b"").unwrap();
        assert_eq!(
            program_for(Some(&exe2), Some(bin.as_os_str())),
            format!("\"{}\"", exe2.display())
        );
        assert_eq!(program_for(None, None), "tuxmouse");
    }

    #[test]
    fn deleted_suffix_of_a_replaced_binary_is_dropped() {
        let t = TempConfig::new();
        let exe = t.0.join(PROGRAM);
        fs::write(&exe, b"").unwrap();
        let gone = t.0.join("tuxmouse (deleted)");
        assert_eq!(program_for(Some(&gone), Some(t.0.as_os_str())), "tuxmouse");
        assert_eq!(
            program_for(Some(&gone), None),
            exe.to_string_lossy().into_owned()
        );
        // A file really called that keeps its name.
        fs::write(&gone, b"").unwrap();
        assert_eq!(
            program_for(Some(&gone), None),
            format!("\"{}\"", gone.display())
        );
    }

    #[test]
    fn quoting() {
        assert_eq!(quote_arg("/usr/bin/tuxmouse"), "/usr/bin/tuxmouse");
        // File text: "/a b/\\$x"
        assert_eq!(quote_arg("/a b/$x"), "\"/a b/\\\\$x\"");
        // A literal backslash: four in the file.
        assert_eq!(quote_arg("/a\\b c"), "\"/a\\\\\\\\b c\"");
        assert_eq!(quote_arg("/a%b"), "\"/a%%b\"");
    }

    #[test]
    fn create_and_remove() {
        let t = TempConfig::new();
        let dir = dir_from(Some(t.0.clone().into_os_string()), None).unwrap();
        assert_eq!(status_in(&dir), Status::default());

        set_in(&dir, true, "tuxmouse", true).unwrap();
        let file = file_in(&dir);
        assert!(file.is_file());
        assert_eq!(
            status_in(&dir),
            Status {
                enabled: true,
                minimized: true
            }
        );

        set_in(&dir, true, "tuxmouse", false).unwrap();
        assert_eq!(
            status_in(&dir),
            Status {
                enabled: true,
                minimized: false
            }
        );

        set_in(&dir, false, "tuxmouse", false).unwrap();
        assert!(!file.exists());
        assert!(!status_in(&dir).enabled);
        // Removing twice is fine.
        set_in(&dir, false, "tuxmouse", false).unwrap();
    }

    #[test]
    fn disabled_entries_count_as_off() {
        let t = TempConfig::new();
        let dir = t.0.join("autostart");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            file_in(&dir),
            "[Desktop Entry]\nExec=tuxmouse --minimized\nHidden=true\n",
        )
        .unwrap();
        assert!(!status_in(&dir).enabled);
        fs::write(
            file_in(&dir),
            "[Desktop Entry]\nExec=tuxmouse\nX-GNOME-Autostart-enabled=false\n",
        )
        .unwrap();
        assert!(!status_in(&dir).enabled);
    }
}
