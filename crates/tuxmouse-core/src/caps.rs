//! Static description of a supported mouse model: its buttons, limits and
//! the verification status of each feature. Drivers provide one `ModelInfo`.

use crate::model::{
    ButtonAction, ConnectionMode, DpiLimits, EffectCaps, LightingLimits, PollingRate,
};
use serde::Serialize;

/// How much confidence we have that a feature works on real hardware.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum FeatureStatus {
    /// Observed working on a physical device.
    HardwareVerified,
    /// Wire format confirmed from the vendor software; not yet exercised on hardware.
    Implemented,
    /// Partially understood; may not behave exactly like the vendor software.
    Experimental,
    /// Not available on this model / platform.
    Unsupported,
}

impl FeatureStatus {
    pub fn label(self) -> &'static str {
        match self {
            FeatureStatus::HardwareVerified => "Hardware verified",
            FeatureStatus::Implemented => "Implemented",
            FeatureStatus::Experimental => "Experimental",
            FeatureStatus::Unsupported => "Unsupported",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum Feature {
    ReadConfig,
    Dpi,
    PollingRate,
    Lighting,
    ButtonMapping,
    Macros,
    Battery,
    LinkStatus,
    FactoryReset,
    ProfileImportExport,
    AppProfiles,
}

/// A physical button.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ButtonInfo {
    pub name: &'static str,
    /// Where the button is ("Top", "Left side", ...), for grouping in the UI.
    pub location: &'static str,
    /// Factory-default action, as a constructor so this can be `const`.
    #[serde(skip)]
    pub default_action: fn() -> ButtonAction,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub vendor_id: u16,
    /// (product id, connection) pairs.
    pub products: &'static [(u16, ConnectionMode)],
    pub buttons: &'static [ButtonInfo],
    pub dpi: DpiLimits,
    pub polling_rates: &'static [PollingRate],
    pub lighting: LightingLimits,
    pub effects: &'static [EffectCaps],
    pub max_macros: usize,
    /// Max events per onboard macro.
    pub max_macro_events: usize,
    pub features: &'static [(Feature, FeatureStatus)],
    /// Short user-facing notes about model quirks (rendered on the device page / `info`).
    pub notes: &'static [&'static str],
}

impl ModelInfo {
    pub fn status(&self, f: Feature) -> FeatureStatus {
        self.features
            .iter()
            .find(|(k, _)| *k == f)
            .map(|(_, s)| *s)
            .unwrap_or(FeatureStatus::Unsupported)
    }
    pub fn connection_for(&self, pid: u16) -> Option<ConnectionMode> {
        self.products
            .iter()
            .find(|(p, _)| *p == pid)
            .map(|(_, c)| *c)
    }
    pub fn effect_caps(&self, e: crate::model::LightingEffect) -> Option<&EffectCaps> {
        self.effects.iter().find(|c| c.effect == e)
    }
}
