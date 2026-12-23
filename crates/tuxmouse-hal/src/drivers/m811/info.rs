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
        assignable: true,
        default_action: || ButtonAction::Mouse(MouseButton::Left),
    },
    ButtonInfo {
        name: "Right button",
        location: "Top",
        assignable: true,
        default_action: || ButtonAction::Mouse(MouseButton::Right),
    },
    ButtonInfo {
        name: "Wheel click",
        location: "Top",
        assignable: true,
        default_action: || ButtonAction::Mouse(MouseButton::Middle),
    },
    ButtonInfo {
        name: "Back",
        location: "Left side",
        assignable: true,
        default_action: || ButtonAction::Mouse(MouseButton::Back),
    },
    ButtonInfo {
        name: "Forward",
        location: "Left side",
        assignable: true,
        default_action: || ButtonAction::Mouse(MouseButton::Forward),
    },
    ButtonInfo {
        name: "DPI +",
        location: "Top",
        assignable: true,
        default_action: || ButtonAction::Special(SpecialFunction::DpiUp),
    },
    ButtonInfo {
        name: "DPI -",
        location: "Top",
        assignable: true,
        default_action: || ButtonAction::Special(SpecialFunction::DpiDown),
    },
    // Matrix slot of the physical Off/On/Eco switch, not a button. Its 50 06 code is
    // preserved as read.
    ButtonInfo {
        name: "Mode switch (underside)",
        location: "Underside",
        assignable: false,
        default_action: || ButtonAction::Raw([0x50, 0x06, 0, 0]),
    },
    ButtonInfo {
        name: "Side key 1",
        location: "Left side keypad",
        assignable: true,
        default_action: || side_key(0x1e),
    },
    ButtonInfo {
        name: "Side key 2",
        location: "Left side keypad",
        assignable: true,
        default_action: || side_key(0x1f),
    },
    ButtonInfo {
        name: "Side key 3",
        location: "Left side keypad",
        assignable: true,
        default_action: || side_key(0x20),
    },
    ButtonInfo {
        name: "Side key 4",
        location: "Left side keypad",
        assignable: true,
        default_action: || side_key(0x21),
    },
    ButtonInfo {
        name: "Side key 5",
        location: "Left side keypad",
        assignable: true,
        default_action: || side_key(0x22),
    },
    ButtonInfo {
        name: "Side key 6",
        location: "Left side keypad",
        assignable: true,
        default_action: || side_key(0x23),
    },
    ButtonInfo {
        name: "Side key 7",
        location: "Left side keypad",
        assignable: true,
        default_action: || side_key(0x24),
    },
    ButtonInfo {
        name: "Side key 8",
        location: "Left side keypad",
        assignable: true,
        default_action: || side_key(0x25),
    },
];

/// Steady quick picks. They are not a restriction: the mouse takes any RGB value
/// (general block, RGB list at 0x5e).
pub static STEADY_PRESETS: [Rgb; 7] = [
    Rgb::new(0xff, 0x00, 0x00), // red
    Rgb::new(0x00, 0xff, 0x00), // green
    Rgb::new(0x00, 0x00, 0xff), // blue
    Rgb::new(0xff, 0xff, 0x00), // yellow
    Rgb::new(0x00, 0xff, 0xff), // cyan
    Rgb::new(0xff, 0x80, 0x00), // orange
    Rgb::new(0xff, 0x00, 0xff), // magenta
];

#[allow(clippy::too_many_arguments)]
const fn fx(
    effect: LightingEffect,
    speed: bool,
    brightness: bool,
    direction: bool,
    colors: usize,
    presets: &'static [Rgb],
    variable_colors: bool,
    status: FeatureStatus,
) -> EffectCaps {
    EffectCaps {
        effect,
        speed,
        brightness,
        direction,
        colors,
        presets,
        variable_colors,
        status,
    }
}

/// Effects offered on this firmware. Mode byte (general block 0x3d): 0 Off, 1 Colorful
/// Streaming, 2 Steady, 3 Breathing, 5 Neon, 6 Colorful Steady, 7 Flicker.
///
/// Hardware results (HARDWARE_VERIFICATION.md): 0,1,2,3,5,7 work. Mode 6 draws nothing
/// (it only shows leftovers of the previous effect). Modes 4 (Colorful Tail), 8 (Stars
/// Twinkle) and 9 (Wave) light nothing on this firmware either, so none of the four is
/// listed and the codec refuses to switch to them.
///
/// Steady takes any RGB value and is hardware-verified. Breathing was verified with a
/// single custom colour only (several colours, speed and brightness were not individually
/// tested). The parameters of the other modes were not exercised, so they are
/// `Implemented`, not `HardwareVerified`.
static EFFECTS: [EffectCaps; 6] = [
    fx(
        LightingEffect::ColorfulStreaming,
        true,
        true,
        true,
        0,
        &[],
        false,
        FeatureStatus::Implemented,
    ),
    fx(
        LightingEffect::Steady,
        false,
        true,
        false,
        1,
        &STEADY_PRESETS,
        false,
        FeatureStatus::HardwareVerified,
    ),
    fx(
        LightingEffect::Breathing,
        true,
        true,
        false,
        7,
        &[],
        true,
        FeatureStatus::Implemented,
    ),
    fx(
        LightingEffect::Neon,
        true,
        false,
        false,
        0,
        &[],
        false,
        FeatureStatus::Implemented,
    ),
    fx(
        LightingEffect::Flicker,
        false,
        false,
        false,
        2,
        &[],
        false,
        FeatureStatus::Implemented,
    ),
    fx(
        LightingEffect::Off,
        false,
        false,
        false,
        0,
        &[],
        false,
        FeatureStatus::HardwareVerified,
    ),
];

/// User-facing model notes.
static NOTES: [&str; 4] = [
    "The wheel LED is the DPI-stage indicator: it shows the colour of the active DPI stage.",
    "Media keys are sent as keyboard usages so they work on Linux. Media player, Email, \
My computer and Web favorites only work on Windows (mouse firmware quirk).",
    "The body lights (side keys, logo, rear strip) cannot be given separate colours: a colour you \
choose applies to all of them. The wheel shows the DPI stage colour.",
    "The Eco position of the switch under the mouse turns all lights off.",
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
                .presets
                .len(),
            7
        );
    }
}
