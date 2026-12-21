//! Static description of the Redragon M811 RGB Pro.

use tuxmouse_core::caps::{ButtonInfo, Feature, FeatureStatus, ModelInfo};
use tuxmouse_core::model::{
    ButtonAction, ConnectionMode, DpiLimits, EffectCaps, LightingEffect, LightingLimits, Modifiers,
    MouseButton, PollingRate, Rgb, SpecialFunction,
};

pub const VENDOR_ID: u16 = 0x258A;
pub const PID_WIRED: u16 = 0x002E;
pub const PID_DONGLE: u16 = 0x002F;

/// Number of button positions the vendor app reads/writes.
pub const BUTTON_COUNT: usize = 16;
/// Maximum number of macro buffers on the device.
pub const MAX_MACROS: usize = 20;
/// Conservative: findings section 6 says "up to 506 bytes" of stream at 3 bytes per event
/// (510-byte stream minus a 2-byte count header and slack = 168 events).
pub const MAX_MACRO_EVENTS: usize = 168;

const fn side_key(usage: u8) -> ButtonAction {
    ButtonAction::Key {
        modifiers: Modifiers(0),
        keys: [usage, 0],
    }
}

static BUTTONS: [ButtonInfo; BUTTON_COUNT] = [
    ButtonInfo {
        name: "Left button",
        location: "Top",
        default_action: || ButtonAction::Mouse(MouseButton::Left),
    },
    ButtonInfo {
        name: "Right button",
        location: "Top",
        default_action: || ButtonAction::Mouse(MouseButton::Right),
    },
    ButtonInfo {
        name: "Wheel click",
        location: "Top",
        default_action: || ButtonAction::Mouse(MouseButton::Middle),
    },
    ButtonInfo {
        name: "Back",
        location: "Left side",
        default_action: || ButtonAction::Mouse(MouseButton::Back),
    },
    ButtonInfo {
        name: "Forward",
        location: "Left side",
        default_action: || ButtonAction::Mouse(MouseButton::Forward),
    },
    ButtonInfo {
        name: "DPI +",
        location: "Top",
        default_action: || ButtonAction::Special(SpecialFunction::DpiUp),
    },
    ButtonInfo {
        name: "DPI -",
        location: "Top",
        default_action: || ButtonAction::Special(SpecialFunction::DpiDown),
    },
    // Meaning of 50 06 is unresolved; the factory default is preserved as a raw code.
    ButtonInfo {
        name: "Top rear button",
        location: "Top",
        default_action: || ButtonAction::Raw([0x50, 0x06, 0, 0]),
    },
    ButtonInfo {
        name: "Side key 1",
        location: "Left side keypad",
        default_action: || side_key(0x1e),
    },
    ButtonInfo {
        name: "Side key 2",
        location: "Left side keypad",
        default_action: || side_key(0x1f),
    },
    ButtonInfo {
        name: "Side key 3",
        location: "Left side keypad",
        default_action: || side_key(0x20),
    },
    ButtonInfo {
        name: "Side key 4",
        location: "Left side keypad",
        default_action: || side_key(0x21),
    },
    ButtonInfo {
        name: "Side key 5",
        location: "Left side keypad",
        default_action: || side_key(0x22),
    },
    ButtonInfo {
        name: "Side key 6",
        location: "Left side keypad",
        default_action: || side_key(0x23),
    },
    ButtonInfo {
        name: "Side key 7",
        location: "Left side keypad",
        default_action: || side_key(0x24),
    },
    ButtonInfo {
        name: "Side key 8",
        location: "Left side keypad",
        default_action: || side_key(0x25),
    },
];

/// Steady colour presets, in on-device index order (vendor Cfg `LedOpt2`). The firmware
/// stores only the index (general block 0x40 low nibble), never an RGB value.
/// Hardware-verified indices: 0 red, 1 green, 5 orange, 7 magenta (index 6 untested).
/// Blue, yellow and cyan (2..4) follow the vendor Cfg order and are NOT hardware-tested.
/// Magenta is listed at palette position 6 but is written as wire index 7 (see
/// [`STEADY_MAGENTA_WIRE_INDEX`]).
pub static STEADY_PALETTE: [Rgb; 7] = [
    Rgb::new(0xff, 0x00, 0x00), // 0 red
    Rgb::new(0x00, 0xff, 0x00), // 1 green
    Rgb::new(0x00, 0x00, 0xff), // 2 blue
    Rgb::new(0xff, 0xff, 0x00), // 3 yellow
    Rgb::new(0x00, 0xff, 0xff), // 4 cyan
    Rgb::new(0xff, 0x80, 0x00), // 5 orange
    Rgb::new(0xff, 0x00, 0xff), // 6 magenta
];

/// Wire index written for magenta: 7 is the value verified on hardware (6 is untested).
pub const STEADY_MAGENTA_WIRE_INDEX: u8 = 7;

/// Names of [`STEADY_PALETTE`] entries, same order.
pub const STEADY_PALETTE_NAMES: [&str; 7] = [
    "red", "green", "blue", "yellow", "cyan", "orange", "magenta",
];

#[allow(clippy::too_many_arguments)]
const fn fx(
    effect: LightingEffect,
    speed: bool,
    brightness: bool,
    direction: bool,
    colors: usize,
    palette: &'static [Rgb],
    status: FeatureStatus,
) -> EffectCaps {
    EffectCaps {
        effect,
        speed,
        brightness,
        direction,
        colors,
        palette,
        status,
    }
}

/// Effects offered on this firmware. Mode byte (general block 0x3d): 0 Off, 1 Colorful
/// Streaming, 2 Steady, 3 Breathing, 5 Neon, 6 Colorful Steady, 7 Flicker.
///
/// Hardware results (HARDWARE_VERIFICATION.md): 0,1,2,3,5,7 work. Mode 6 renders a static
/// single-colour front-to-back gradient (kept, but Experimental). Modes 4 (Colorful Tail),
/// 8 (Stars Twinkle) and 9 (Wave) light nothing on this firmware, so they are NOT listed and
/// the codec refuses to switch to them (it still decodes them if the device reports one).
///
/// Steady's colour is a preset index (see [`STEADY_PALETTE`]). Hardware only confirmed that
/// modes 1, 2, 3, 5 and 7 render; their speed, brightness, direction and colour parameters
/// were not exercised (Steady: indices 0, 1, 5, 7 only), so those effects are `Implemented`,
/// not `HardwareVerified`. Breathing's colour list is unverified.
static EFFECTS: [EffectCaps; 6] = [
    fx(
        LightingEffect::ColorfulStreaming,
        true,
        true,
        true,
        0,
        &[],
        FeatureStatus::Implemented,
    ),
    fx(
        LightingEffect::Steady,
        false,
        true,
        false,
        1,
        &STEADY_PALETTE,
        FeatureStatus::Implemented,
    ),
    fx(
        LightingEffect::Breathing,
        true,
        true,
        false,
        7,
        &[],
        FeatureStatus::Implemented,
    ),
    fx(
        LightingEffect::Neon,
        true,
        false,
        false,
        0,
        &[],
        FeatureStatus::Implemented,
    ),
    fx(
        LightingEffect::Flicker,
        false,
        false,
        false,
        2,
        &[],
        FeatureStatus::Implemented,
    ),
    fx(
        LightingEffect::Off,
        false,
        false,
        false,
        0,
        &[],
        FeatureStatus::HardwareVerified,
    ),
];

/// User-facing model notes.
static NOTES: [&str; 3] = [
    "The wheel LED is the DPI-stage indicator: it shows the colour of the active DPI stage.",
    "Media keys are sent as keyboard usages so they work on Linux. Media player, Email, \
My computer and Web favorites only work on Windows (mouse firmware quirk).",
    "Steady lighting offers 7 preset colours only; the mouse stores a preset number, not an RGB value.",
];

static PRODUCTS: [(u16, ConnectionMode); 2] = [
    (PID_WIRED, ConnectionMode::Wired),
    (PID_DONGLE, ConnectionMode::Wireless),
];

static RATES: [PollingRate; 4] = PollingRate::ALL;

static FEATURES: [(Feature, FeatureStatus); 11] = [
    (Feature::ReadConfig, FeatureStatus::HardwareVerified),
    (Feature::Battery, FeatureStatus::HardwareVerified),
    (Feature::LinkStatus, FeatureStatus::HardwareVerified),
    (Feature::Dpi, FeatureStatus::HardwareVerified),
    (Feature::PollingRate, FeatureStatus::HardwareVerified),
    (Feature::ButtonMapping, FeatureStatus::HardwareVerified),
    (Feature::Lighting, FeatureStatus::HardwareVerified),
    (Feature::FactoryReset, FeatureStatus::Implemented),
    (Feature::ProfileImportExport, FeatureStatus::Implemented),
    (Feature::Macros, FeatureStatus::Experimental),
    (Feature::AppProfiles, FeatureStatus::Experimental),
];

pub static M811: ModelInfo = ModelInfo {
    id: "redragon-m811-rgb-pro",
    name: "Redragon M811 RGB Pro",
    vendor_id: VENDOR_ID,
    products: &PRODUCTS,
    buttons: &BUTTONS,
    dpi: DpiLimits {
        min: 50,
        max: 26000,
        step: 50,
        max_stages: 8,
    },
    polling_rates: &RATES,
    lighting: LightingLimits {
        max_speed: 4,
        max_brightness: 4,
    },
    effects: &EFFECTS,
    max_macros: MAX_MACROS,
    max_macro_events: MAX_MACRO_EVENTS,
    features: &FEATURES,
    notes: &NOTES,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn button_defaults_match_hardware_dump() {
        assert_eq!(M811.buttons.len(), BUTTON_COUNT);
        assert_eq!(
            (M811.buttons[0].default_action)(),
            ButtonAction::Mouse(MouseButton::Left)
        );
        assert_eq!((M811.buttons[15].default_action)(), side_key(0x25));
    }

    #[test]
    fn statuses() {
        assert_eq!(
            M811.status(Feature::ReadConfig),
            FeatureStatus::HardwareVerified
        );
        assert_eq!(
            M811.status(Feature::Lighting),
            FeatureStatus::HardwareVerified
        );
        assert_eq!(M811.status(Feature::Dpi), FeatureStatus::HardwareVerified);
        assert_eq!(M811.status(Feature::Macros), FeatureStatus::Experimental);
        assert_eq!(
            M811.status(Feature::FactoryReset),
            FeatureStatus::Implemented
        );
        assert!(M811.effect_caps(LightingEffect::Wave).is_none());
        assert_eq!(
            M811.effect_caps(LightingEffect::Steady)
                .unwrap()
                .palette
                .len(),
            7
        );
    }
}
