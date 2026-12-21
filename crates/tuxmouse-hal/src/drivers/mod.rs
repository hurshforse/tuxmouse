//! Model drivers. Each supported mouse implements [`MouseDriver`] and is
//! registered in [`registry`]. See docs/ARCHITECTURE.md.
//!
//! CONTRACT (stable; implementations may change, signatures may not):

pub mod m811;

use crate::{HalError, Transport};
use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::model::{ConnectionMode, DeviceConfig, DeviceStatus};

pub trait MouseDriver: Send {
    fn model(&self) -> &'static ModelInfo;
    fn connection(&self) -> ConnectionMode;
    fn read_config(&mut self) -> Result<DeviceConfig, HalError>;
    /// Read-modify-write; only blocks whose content changed are written.
    fn write_config(&mut self, cfg: &DeviceConfig) -> Result<(), HalError>;
    fn read_status(&mut self) -> Result<DeviceStatus, HalError>;
    fn factory_reset(&mut self) -> Result<(), HalError>;
    /// Active DPI stage (0-based index into `DpiSettings.stages`), e.g. after the user
    /// pressed the mouse's DPI button. Default: full `read_config`.
    fn read_active_stage(&mut self) -> Result<usize, HalError> {
        Ok(self.read_config()?.dpi.current)
    }

    /// Additive (default no-op): allow writes whose wire format is not yet
    /// hardware-verified (onboard macros).
    fn set_experimental(&mut self, _enabled: bool) {}
    /// Additive (default no-op): skip inter-command sleeps. Simulator/tests only.
    #[doc(hidden)]
    fn set_fast_timing(&mut self, _fast: bool) {}
}

/// Constructor for a driver over an opened transport.
pub type DriverCtor =
    fn(Box<dyn Transport>, u16 /* pid */) -> Result<Box<dyn MouseDriver>, HalError>;

static REGISTRY: [(&ModelInfo, DriverCtor); 1] = [(&m811::info::M811, m811::new_boxed)];

/// All supported models: (model info, constructor).
pub fn registry() -> &'static [(&'static ModelInfo, DriverCtor)] {
    &REGISTRY
}
