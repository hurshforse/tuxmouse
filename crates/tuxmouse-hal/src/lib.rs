//! Hardware abstraction layer for TuxMouse.
//!
//! Protocol-independent infrastructure: transports, HID descriptor parsing,
//! device discovery and hotplug monitoring. Model drivers live in [`drivers`].

pub mod discovery;
pub mod drivers;
pub mod error;
pub mod hid_descriptor;
pub mod hotplug;
pub mod sim;
pub mod transport;
pub mod worker;

pub use discovery::{HidNodeInfo, SupportedId, discover, pick_config_interface};
pub use error::HalError;
pub use hid_descriptor::{ReportInfo, ReportKind, parse_report_descriptor};
pub use hotplug::{HotplugEvent, HotplugMonitor};
pub use sim::{SimControl, SimHandle, SimulatedM811};
pub use transport::Transport;
pub use transport::hidraw::HidrawTransport;
pub use transport::mock::{DeviceSim, Direction, MockTransport, ScriptedSim};
