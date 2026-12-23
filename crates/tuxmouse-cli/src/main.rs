//! `tuxmousectl`: diagnostics for TuxMouse.
//!
//! Diagnostics (`list`, `descriptor`, `probe`) plus model-level configuration
//! (`info`, `dump`, `set`, `export`, `import`, `reset`) through the driver registry.

mod commands;
mod probe;
mod session;
mod spec;

use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tuxmouse_hal::discovery::{CONFIG_REPORT_LEN, read_sysfs_descriptor};
use tuxmouse_hal::{
    HalError, HidrawTransport, ReportInfo, SupportedId, discover, parse_report_descriptor,
    pick_config_interface,
};

/// Devices TuxMouse knows about (Redragon M811 RGB Pro: wired / 2.4 GHz dongle).
const SUPPORTED: &[SupportedId] = &[
    SupportedId {
        vid: 0x258A,
        pid: 0x002E,
    },
    SupportedId {
        vid: 0x258A,
        pid: 0x002F,
    },
];

#[derive(Parser)]
#[command(name = "tuxmousectl", version, about = "TuxMouse diagnostics tool")]
struct Cli {
    /// Enable verbose (debug) logging; use RUST_LOG for finer control.
    #[arg(short, long, global = true)]
    verbose: bool,
    /// hidraw config node to use (default: auto-discover). Only for model-level commands.
    #[arg(long, global = true, value_name = "/dev/hidrawN")]
    device: Option<PathBuf>,
    /// Use the built-in simulated M811 instead of hardware, also enabled by TUXMOUSE_SIMULATE=1
    /// (state lives for one invocation).
    #[arg(long, global = true)]
    simulate: bool,
    /// Skip the confirmation prompt for writes (required when stdin is not a terminal).
    #[arg(short = 'y', long, global = true)]
    yes: bool,
    /// Enable features whose wire format is not hardware-verified (onboard macros).
    #[arg(long, global = true)]
    experimental: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum SetCmd {
    /// Set the DPI stages, e.g. `set dpi --stages 800,1600,3200 --current 2`.
    Dpi {
        /// Comma-separated DPI values, one per stage (1..=5 stages).
        #[arg(long)]
        stages: String,
        /// Active stage, 1-based (default: keep the current one).
        #[arg(long)]
        current: Option<usize>,
    },
    /// Set the polling rate: 125, 250, 500 or 1000.
    Polling { rate: String },
    /// Set the lighting effect and its parameters.
    Lighting {
        /// colorfulstreaming, steady, breathing, neon, flicker or off
        effect: String,
        /// Effect speed, 0..=4 (effects that support it).
        #[arg(long)]
        speed: Option<u8>,
        /// Effect brightness, 0..=4 (effects that support it).
        #[arg(long)]
        brightness: Option<u8>,
        /// Colour(s) as #rrggbb or a name (red, green, blue, yellow, cyan, orange, magenta);
        /// repeat the flag or separate with commas. Steady takes 1 colour, breathing 1 to 7,
        /// flicker 2.
        #[arg(long, value_name = "#RRGGBB", action = clap::ArgAction::Append)]
        color: Vec<String>,
    },
    /// Assign an action to a button.
    #[command(after_help = spec::ACTION_HELP)]
    Button {
        /// Button number (1-based, as shown by `dump`) or name: left, right, middle, back,
        /// forward, dpi+, dpi-, side1..side8
        slot: String,
        /// Action spec, e.g. left, key:ctrl+shift+a, media:volup, dpi:up, disable
        action: String,
    },
}

#[derive(Subcommand)]
enum Cmd {
    /// List supported devices, their hidraw nodes and access permissions.
    List,
    /// Print the parsed report table of a hidraw node (read from sysfs; no device I/O).
    Descriptor {
        /// e.g. /dev/hidraw5
        devnode: PathBuf,
    },
    /// Read-only protocol probe (allowlisted pure queries only; never writes config).
    Probe {
        /// e.g. /dev/hidraw5 (the config interface)
        devnode: PathBuf,
        /// Also read the 20 macro slots.
        #[arg(long)]
        macros: bool,
        /// Save each raw reply as a hex fixture in this directory.
        #[arg(long)]
        save: Option<PathBuf>,
    },
    /// Show model, connection, firmware id, battery, online state and feature status.
    Info,
    /// Print the decoded configuration of the connected mouse.
    Dump {
        /// Machine-readable JSON instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Change a setting on the mouse (shows the change and asks for confirmation).
    Set {
        #[command(subcommand)]
        what: SetCmd,
    },
    /// Save the mouse configuration as a TuxMouse profile file.
    Export {
        file: PathBuf,
        /// Profile name stored in the file (default: file name).
        #[arg(long)]
        name: Option<String>,
    },
    /// Load a profile file onto the mouse.
    Import { file: PathBuf },
    /// Restore factory defaults (refused without --yes).
    Reset,
}

fn main() {
    let cli = Cli::parse();
    let mut b = env_logger::Builder::from_default_env();
    if cli.verbose {
        b.filter_level(log::LevelFilter::Debug);
    }
    b.init();
    let confirm = if cli.yes {
        commands::Confirm::Yes
    } else {
        commands::Confirm::Ask
    };
    let simulate = cli.simulate || std::env::var("TUXMOUSE_SIMULATE").is_ok_and(|v| v == "1");
    let opts = session::ConnectOpts {
        device: cli.device.as_deref(),
        simulate,
        experimental: cli.experimental,
    };
    if simulate
        && matches!(
            cli.cmd,
            Cmd::List | Cmd::Descriptor { .. } | Cmd::Probe { .. }
        )
    {
        eprintln!(
            "error: --simulate (or TUXMOUSE_SIMULATE=1) does not apply to list, descriptor or probe: they always talk to real hidraw devices."
        );
        std::process::exit(2);
    }
    let res: Result<(), session::CliError> = match cli.cmd {
        Cmd::List => list().map_err(Into::into),
        Cmd::Descriptor { devnode } => descriptor(&devnode).map_err(Into::into),
        Cmd::Probe {
            devnode,
            macros,
            save,
        } => probe::probe(&devnode, macros, save.as_deref()).map_err(Into::into),
        cmd => run_model_cmd(cmd, &opts, confirm),
    };
    if let Err(e) = res {
        // Messages can echo values from a profile file.
        eprintln!("error: {}", commands::clean_lines(&e.0));
        std::process::exit(1);
    }
}

fn run_model_cmd(
    cmd: Cmd,
    opts: &session::ConnectOpts,
    confirm: commands::Confirm,
) -> Result<(), session::CliError> {
    use commands as c;
    // Refuse before touching the device.
    if matches!(cmd, Cmd::Reset) && confirm != c::Confirm::Yes {
        return Err(
            "Refusing to factory-reset without --yes. This erases the DPI, lighting, button and \
             macro settings of the current connection mode."
                .into(),
        );
    }
    let mut s = session::connect(opts)?;
    let out = &mut std::io::stdout().lock();
    match cmd {
        Cmd::Info => c::info(&mut s, out),
        Cmd::Dump { json } => c::dump(&mut s, json, out),
        Cmd::Export { file, name } => c::export(&mut s, &file, name.as_deref(), confirm, out),
        Cmd::Import { file } => c::import(&mut s, &file, confirm, out),
        Cmd::Reset => c::reset(&mut s, confirm, out),
        Cmd::Set { what } => match what {
            SetCmd::Dpi { stages, current } => c::set_dpi(&mut s, &stages, current, confirm, out),
            SetCmd::Polling { rate } => c::set_polling(&mut s, &rate, confirm, out),
            SetCmd::Lighting {
                effect,
                speed,
                brightness,
                color,
            } => c::set_lighting(
                &mut s,
                &c::LightingArgs {
                    effect: &effect,
                    speed,
                    brightness,
                    colors: &color,
                },
                confirm,
                out,
            ),
            SetCmd::Button { slot, action } => c::set_button(&mut s, &slot, &action, confirm, out),
        },
        Cmd::List | Cmd::Descriptor { .. } | Cmd::Probe { .. } => unreachable!(),
    }
}

fn print_reports(reports: &[ReportInfo], indent: &str) {
    println!(
        "{indent}{:<4} {:<8} {:<7} bytes(incl id)",
        "id", "kind", "page"
    );
    for r in reports {
        println!(
            "{indent}{:<4} {:<8} {:#06x}  {}",
            r.id,
            format!("{:?}", r.kind),
            r.usage_page,
            r.len
        );
    }
}

fn list() -> Result<(), HalError> {
    let nodes = discover(SUPPORTED)?;
    if nodes.is_empty() {
        println!("No supported devices found (looking for 258a:002e / 258a:002f).");
        return Ok(());
    }
    let config = pick_config_interface(&nodes).map(|n| n.devnode.clone());
    let mut denied = false;
    for n in &nodes {
        let iface = n.interface.map_or("?".to_string(), |i| i.to_string());
        let role = if Some(&n.devnode) == config.as_ref() {
            format!("  [config interface: Feature report of {CONFIG_REPORT_LEN} bytes]")
        } else {
            String::new()
        };
        println!(
            "{}  {:04x}:{:04x}  interface {}  \"{}\"  phys={}{}",
            n.devnode.display(),
            n.vid,
            n.pid,
            iface,
            commands::clean(&n.name),
            commands::clean(&n.phys),
            role
        );
        match HidrawTransport::check_access(&n.devnode) {
            Ok(()) => println!("    access: read/write OK"),
            Err(e @ HalError::PermissionDenied { .. }) => {
                denied = true;
                println!("    access: DENIED ({e})");
            }
            Err(e) => println!("    access: error ({e})"),
        }
        print_reports(&n.report_ids, "    ");
    }
    if denied {
        println!(
            "\nHint: install data/udev/70-tuxmouse.rules to /usr/lib/udev/rules.d/, then run\n  \
             sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=hidraw\n\
             and replug the device if needed."
        );
    }
    Ok(())
}

fn descriptor(devnode: &std::path::Path) -> Result<(), HalError> {
    let raw = read_sysfs_descriptor(devnode)?;
    println!("{}: {} descriptor bytes", devnode.display(), raw.len());
    print_reports(&parse_report_descriptor(&raw), "");
    Ok(())
}
