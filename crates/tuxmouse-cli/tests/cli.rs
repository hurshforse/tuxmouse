//! End-to-end tests of the built `tuxmousectl` binary against `--simulate`
//! (no hidraw/USB access). Simulator state lives for one process, so each
//! invocation starts from the factory dump.

use std::path::PathBuf;
use std::process::{Command, Stdio};

struct Out {
    ok: bool,
    stdout: String,
    stderr: String,
}

fn ctl(args: &[&str]) -> Out {
    let o = Command::new(env!("CARGO_BIN_EXE_tuxmousectl"))
        .arg("--simulate")
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run tuxmousectl");
    Out {
        ok: o.status.success(),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("tuxmousectl-e2e-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d.join(name)
}

#[test]
fn info() {
    let o = ctl(&["info"]);
    assert!(o.ok, "{}", o.stderr);
    for needle in [
        "Redragon",
        "2.4 GHz",
        "2911",
        "32%",
        "Online:       yes",
        "Features:",
    ] {
        assert!(
            o.stdout.contains(needle),
            "missing {needle:?} in\n{}",
            o.stdout
        );
    }
}

#[test]
fn dump_text_and_json() {
    let o = ctl(&["dump"]);
    assert!(o.ok, "{}", o.stderr);
    assert!(
        o.stdout.contains("Polling rate: 125 Hz") && o.stdout.contains("Left click"),
        "{}",
        o.stdout
    );
    // The mode switch is not listed; the other buttons keep their numbers.
    assert!(
        !o.stdout.contains("Mode switch")
            && !o.stdout.contains("\n   8  ")
            && o.stdout.contains("\n   9  Side key 1"),
        "{}",
        o.stdout
    );
    let j = ctl(&["dump", "--json"]);
    assert!(j.ok, "{}", j.stderr);
    let v: serde_json::Value = serde_json::from_str(&j.stdout).unwrap();
    assert_eq!(v["config"]["buttons"].as_array().unwrap().len(), 16);
    assert_eq!(v["config"]["dpi"]["stages"].as_array().unwrap().len(), 5);
}

#[test]
fn set_dpi() {
    let o = ctl(&[
        "set",
        "dpi",
        "--stages",
        "800,1600,3200",
        "--current",
        "2",
        "--yes",
    ]);
    assert!(o.ok, "{}", o.stderr);
    assert!(
        o.stdout.contains("800, 1600, 3200") && o.stdout.contains("Applied"),
        "{}",
        o.stdout
    );
    let bad = ctl(&["set", "dpi", "--stages", "801", "--yes"]);
    assert!(!bad.ok);
    assert!(bad.stderr.contains("error:"), "{}", bad.stderr);
}

#[test]
fn set_polling() {
    let o = ctl(&["set", "polling", "1000", "--yes"]);
    assert!(o.ok, "{}", o.stderr);
    assert!(o.stdout.contains("125 Hz -> 1000 Hz"), "{}", o.stdout);
    assert!(!ctl(&["set", "polling", "42", "--yes"]).ok);
}

#[test]
fn set_lighting() {
    let o = ctl(&[
        "set",
        "lighting",
        "breathing",
        "--speed",
        "2",
        "--brightness",
        "3",
        "--color",
        "#ff8800",
        "--yes",
    ]);
    assert!(o.ok, "{}", o.stderr);
    assert!(
        o.stdout
            .contains("Lighting effect: Colorful Streaming -> Breathing"),
        "{}",
        o.stdout
    );
    let steady = ctl(&["set", "lighting", "steady", "--color", "orange", "--yes"]);
    assert!(steady.ok, "{}", steady.stderr);
    let custom = ctl(&["set", "lighting", "steady", "--color", "#ff286e", "--yes"]);
    assert!(
        custom.ok && custom.stdout.contains("#ff286e"),
        "{}{}",
        custom.stdout,
        custom.stderr
    );
    let wave = ctl(&["set", "lighting", "wave", "--yes"]);
    assert!(
        !wave.ok && wave.stderr.contains("not supported"),
        "{}",
        wave.stderr
    );
    let bad = ctl(&["set", "lighting", "neon", "--brightness", "1", "--yes"]);
    assert!(
        !bad.ok && bad.stderr.contains("brightness"),
        "{}",
        bad.stderr
    );
}

#[test]
fn set_button() {
    let o = ctl(&["set", "button", "side3", "key:ctrl+shift+a", "--yes"]);
    assert!(o.ok, "{}", o.stderr);
    assert!(o.stdout.contains("Ctrl+Shift+A"), "{}", o.stdout);
    let bad = ctl(&["set", "button", "left", "disable", "--yes"]);
    assert!(
        !bad.ok
            && bad
                .stderr
                .contains("At least one button must be configured as click!")
    );
    assert!(!ctl(&["set", "button", "nosuch", "left", "--yes"]).ok);
    for slot in ["8", "toprear", "mode"] {
        let o = ctl(&["set", "button", slot, "disable", "--yes"]);
        assert!(
            !o.ok && o.stderr.contains("power/Eco switch"),
            "{slot}: {}",
            o.stderr
        );
    }
}

#[test]
fn writes_refused_without_confirmation() {
    // stdin is /dev/null: no tty, no --yes => refuse.
    let o = ctl(&["set", "polling", "500"]);
    assert!(!o.ok && o.stderr.contains("--yes"), "{}", o.stderr);
}

#[test]
fn export_then_import() {
    let f = tmp("profile.json");
    let _ = std::fs::remove_file(&f);
    let o = ctl(&["export", f.to_str().unwrap(), "--name", "Test"]);
    assert!(o.ok, "{}", o.stderr);
    let text = std::fs::read_to_string(&f).unwrap();
    assert!(text.contains("\"name\": \"Test\""));
    // Importing the exported (identical) config is a no-op.
    let i = ctl(&["import", f.to_str().unwrap(), "--yes"]);
    assert!(i.ok, "{}", i.stderr);
    assert!(i.stdout.contains("No changes"), "{}", i.stdout);
    // Edit the profile to a different polling rate and import it.
    std::fs::write(&f, text.replace("Hz125", "Hz500")).unwrap();
    let i = ctl(&["import", f.to_str().unwrap(), "--yes"]);
    assert!(i.ok, "{}", i.stderr);
    assert!(i.stdout.contains("125 Hz -> 500 Hz"), "{}", i.stdout);
    // An old profile with something else on the mode switch leaves it alone.
    let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
    let slot = &mut old["config"]["buttons"][7];
    assert_ne!(*slot, "Disabled");
    *slot = "Disabled".into();
    std::fs::write(&f, old.to_string()).unwrap();
    let i = ctl(&["import", f.to_str().unwrap(), "--yes"]);
    assert!(i.ok, "{}", i.stderr);
    assert!(i.stdout.contains("No changes"), "{}", i.stdout);
    std::fs::write(&f, "garbage").unwrap();
    assert!(!ctl(&["import", f.to_str().unwrap(), "--yes"]).ok);
    let _ = std::fs::remove_file(&f);
}

#[test]
fn reset() {
    let refused = ctl(&["reset"]);
    assert!(
        !refused.ok && refused.stderr.contains("--yes"),
        "{}",
        refused.stderr
    );
    let o = ctl(&["reset", "--yes"]);
    assert!(o.ok, "{}", o.stderr);
    assert!(o.stdout.contains("Factory reset done"), "{}", o.stdout);
}

#[test]
fn existing_subcommands_still_parse() {
    for sub in ["list", "descriptor", "probe"] {
        let o = Command::new(env!("CARGO_BIN_EXE_tuxmousectl"))
            .args([sub, "--help"])
            .output()
            .unwrap();
        assert!(o.status.success(), "{sub} --help");
    }
}

/// Runs without `--simulate`: the device path does not exist, so an ignored
/// variable can only fail, never reach real hardware.
fn ctl_env(value: &str, args: &[&str]) -> Out {
    let o = Command::new(env!("CARGO_BIN_EXE_tuxmousectl"))
        .env("TUXMOUSE_SIMULATE", value)
        .args(["--device", "/nonexistent"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .expect("run tuxmousectl");
    Out {
        ok: o.status.success(),
        stdout: String::from_utf8_lossy(&o.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&o.stderr).into_owned(),
    }
}

#[test]
fn simulate_env_var() {
    let o = ctl_env("1", &["info"]);
    assert!(o.ok && o.stdout.contains("simulated"), "{}", o.stderr);
    let w = ctl_env("1", &["set", "polling", "1000", "--yes"]);
    assert!(w.ok && w.stdout.contains("simulated"), "{}", w.stderr);
    assert!(!ctl_env("0", &["info"]).ok);
    // Only subcommands taking an explicit (nonexistent) node: never `list` here.
    for sub in ["descriptor", "probe"] {
        let r = ctl_env("1", &[sub, "/nonexistent"]);
        assert!(
            !r.ok && r.stderr.contains("TUXMOUSE_SIMULATE"),
            "{}",
            r.stderr
        );
    }
}

#[test]
fn lighting_help_omits_refused_effect() {
    let o = ctl(&["set", "lighting", "--help"]);
    assert!(o.ok && !o.stdout.contains("colorfulsteady"), "{}", o.stdout);
}
