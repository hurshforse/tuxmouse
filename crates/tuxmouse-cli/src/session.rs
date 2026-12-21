//! Connecting to a mouse (real hidraw node or the simulator) through the driver registry.

use crate::SUPPORTED;
use std::path::{Path, PathBuf};
use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::model::ConnectionMode;
use tuxmouse_hal::drivers::{MouseDriver, registry};
use tuxmouse_hal::worker::friendly_error;
use tuxmouse_hal::{
    HalError, HidrawTransport, MockTransport, SimulatedM811, Transport, discover,
    pick_config_interface,
};

/// A user-facing error (already worded for the terminal).
#[derive(Debug)]
pub struct CliError(pub String);

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<HalError> for CliError {
    fn from(e: HalError) -> Self {
        CliError(friendly_error(&e))
    }
}

impl From<String> for CliError {
    fn from(s: String) -> Self {
        CliError(s)
    }
}

impl From<&str> for CliError {
    fn from(s: &str) -> Self {
        CliError(s.to_string())
    }
}

impl From<std::io::Error> for CliError {
    fn from(e: std::io::Error) -> Self {
        CliError(format!("I/O error: {e}"))
    }
}

pub struct Session {
    pub driver: Box<dyn MouseDriver>,
    pub model: &'static ModelInfo,
    pub connection: ConnectionMode,
    /// Where the mouse was found ("simulated" for `--simulate`).
    pub origin: String,
    pub pid: u16,
    pub simulated: bool,
    /// Whether onboard macros are read/written (`--experimental`).
    pub experimental: bool,
}

pub struct ConnectOpts<'a> {
    pub device: Option<&'a Path>,
    pub simulate: bool,
    pub experimental: bool,
}

fn build(
    transport: Box<dyn Transport>,
    vid: u16,
    pid: u16,
    origin: String,
    simulated: bool,
    experimental: bool,
) -> Result<Session, CliError> {
    let (model, ctor) = registry()
        .iter()
        .find(|(m, _)| m.vendor_id == vid && m.connection_for(pid).is_some())
        .ok_or_else(|| CliError(format!("No driver for device {vid:04x}:{pid:04x}.")))?;
    let mut driver = ctor(transport, pid)?;
    driver.set_experimental(experimental);
    if simulated {
        driver.set_fast_timing(true);
    }
    let connection = driver.connection();
    Ok(Session {
        driver,
        model,
        connection,
        origin,
        pid,
        simulated,
        experimental,
    })
}

/// Session over a fresh simulated dongle (also used by tests).
pub fn simulated(pid: u16, experimental: bool) -> Result<Session, CliError> {
    simulated_with(SimulatedM811::new(pid)?, experimental)
}

/// Session over a given simulator (tests that need a pre-seeded device).
pub fn simulated_with(sim: SimulatedM811, experimental: bool) -> Result<Session, CliError> {
    let pid = sim.pid();
    let t: Box<dyn Transport> = Box::new(MockTransport::new(Box::new(sim)));
    build(t, 0x258A, pid, "simulated".into(), true, experimental)
}

pub fn connect(o: &ConnectOpts) -> Result<Session, CliError> {
    if o.simulate {
        return simulated(0x002F, o.experimental);
    }
    let devnode: PathBuf = match o.device {
        Some(p) => p.to_path_buf(),
        None => {
            let nodes = discover(SUPPORTED)?;
            match pick_config_interface(&nodes) {
                Some(n) => n.devnode.clone(),
                None if nodes.is_empty() => {
                    return Err(CliError(
                        "No supported mouse found (looking for 258a:002e / 258a:002f). \
                         Plug in the mouse or its 2.4 GHz receiver, or try --simulate."
                            .into(),
                    ));
                }
                None => {
                    return Err(CliError(
                        "Found the device but not its configuration interface; \
                         pass --device /dev/hidrawN (see `tuxmousectl list`)."
                            .into(),
                    ));
                }
            }
        }
    };
    let t = HidrawTransport::open(&devnode)?;
    let (_, vid, pid) = t.raw_info()?;
    build(
        Box::new(t),
        vid,
        pid,
        devnode.display().to_string(),
        false,
        o.experimental,
    )
}
