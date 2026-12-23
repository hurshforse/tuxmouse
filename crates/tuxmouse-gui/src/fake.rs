//! Model lookup plus a GUI-private fallback description of the Redragon M811
//! RGB Pro, used when the HAL driver registry does not (yet) provide one and
//! by the hidden `TUXMOUSE_GUI_FAKE=1` development path.
//!
//! Nothing in here talks to hardware.

use std::collections::BTreeMap;
use tuxmouse_core::caps::{ButtonInfo, ModelInfo};
use tuxmouse_core::model::{
    ButtonAction, ConnectionMode, DeviceConfig, DeviceStatus, DpiLimits, DpiSettings, DpiStage,
    EffectParams, Lighting, LightingEffect, LightingLimits, Modifiers, MouseButton, PollingRate,
    Rgb, SpecialFunction,
};

fn key(usage: u8) -> ButtonAction {
    ButtonAction::Key {
        modifiers: Modifiers(0),
        keys: [usage, 0],
    }
}

const fn btn(
    name: &'static str,
    location: &'static str,
    default_action: fn() -> ButtonAction,
) -> ButtonInfo {
    ButtonInfo {
        name,
        location,
        assignable: true,
        default_action,
    }
}

static BUTTONS: [ButtonInfo; 16] = [
    btn("Left button", "Top", || {
        ButtonAction::Mouse(MouseButton::Left)
    }),
    btn("Right button", "Top", || {
        ButtonAction::Mouse(MouseButton::Right)
    }),
    btn("Wheel click", "Top", || {
        ButtonAction::Mouse(MouseButton::Middle)
    }),
    btn("Back", "Left side", || {
        ButtonAction::Mouse(MouseButton::Back)
    }),
    btn("Forward", "Left side", || {
        ButtonAction::Mouse(MouseButton::Forward)
    }),
    btn("DPI +", "Top", || {
        ButtonAction::Special(SpecialFunction::DpiUp)
    }),
    btn("DPI −", "Top", || {
        ButtonAction::Special(SpecialFunction::DpiDown)
    }),
    ButtonInfo {
        name: "Mode switch (underside)",
        location: "Underside",
        assignable: false,
        default_action: || ButtonAction::Raw([0x50, 0x06, 0, 0]),
    },
    btn("Side key 1", "Side grid", || key(0x1e)),
    btn("Side key 2", "Side grid", || key(0x1f)),
    btn("Side key 3", "Side grid", || key(0x20)),
    btn("Side key 4", "Side grid", || key(0x21)),
    btn("Side key 5", "Side grid", || key(0x22)),
    btn("Side key 6", "Side grid", || key(0x23)),
    btn("Side key 7", "Side grid", || key(0x24)),
    btn("Side key 8", "Side grid", || key(0x25)),
];

/// Lighting effects, feature statuses and notes are shared with the HAL's
/// hardware-verified M811 description so the fallback cannot drift from it.
use tuxmouse_hal::drivers::m811::info::M811 as HAL_M811;

/// GUI-private fallback model description of the M811.
pub static M811: ModelInfo = ModelInfo {
    id: "redragon-m811",
    name: "Redragon M811 RGB Pro",
    vendor_id: 0x258a,
    products: &[
        (0x002e, ConnectionMode::Wired),
        (0x002f, ConnectionMode::Wireless),
    ],
    buttons: &BUTTONS,
    dpi: DpiLimits {
        min: 50,
        max: 26000,
        step: 50,
        max_stages: 8,
    },
    polling_rates: &PollingRate::ALL,
    lighting: LightingLimits {
        max_speed: 4,
        max_brightness: 4,
    },
    effects: HAL_M811.effects,
    max_macros: 20,
    max_macro_events: 168,
    features: HAL_M811.features,
    notes: HAL_M811.notes,
};

/// The M811 model: from the HAL registry when available, otherwise the fallback.
pub fn m811_model() -> &'static ModelInfo {
    tuxmouse_hal::drivers::registry()
        .iter()
        .map(|(m, _)| *m)
        .find(|m| m.products.iter().any(|(pid, _)| *pid == 0x002f))
        .unwrap_or(&M811)
}

/// A configuration matching the factory defaults / the live dump of the user's mouse.
pub fn default_config(model: &ModelInfo) -> DeviceConfig {
    let stage = |x: u32, c: Rgb| DpiStage { x, y: x, color: c };
    let stages = vec![
        stage(1000, Rgb::new(255, 0, 0)),
        stage(2000, Rgb::new(0, 0, 255)),
        stage(4000, Rgb::new(0, 255, 0)),
        stage(8000, Rgb::new(255, 255, 0)),
        stage(26000, Rgb::new(255, 0, 255)),
    ];
    let palette = [
        Rgb::new(255, 0, 0),
        Rgb::new(0, 255, 0),
        Rgb::new(0, 0, 255),
        Rgb::new(255, 255, 0),
        Rgb::new(0, 255, 255),
        Rgb::new(255, 128, 0),
        Rgb::new(255, 0, 255),
    ];
    let mut params = BTreeMap::new();
    for caps in model.effects {
        params.insert(
            caps.effect,
            EffectParams {
                speed: 2,
                brightness: model.lighting.max_brightness,
                reverse: false,
                colors: palette.iter().copied().cycle().take(caps.colors).collect(),
            },
        );
    }
    DeviceConfig {
        polling_rate: PollingRate::Hz125,
        dpi: DpiSettings {
            stages,
            current: 0,
            xy_independent: false,
        },
        lighting: Lighting {
            effect: LightingEffect::ColorfulStreaming,
            params,
        },
        buttons: model.buttons.iter().map(|b| (b.default_action)()).collect(),
        macros: Vec::new(),
    }
}

/// Development aid (`TUXMOUSE_GUI_DEMO=1`): a sample macro and a few remaps
/// so every editor state can be screenshotted.
pub fn add_demo_content(cfg: &mut DeviceConfig) {
    use tuxmouse_core::model::{Macro, MacroEvent, MacroRepeat};
    let ev = vec![
        MacroEvent::KeyDown(0xe0),
        MacroEvent::Delay(20),
        MacroEvent::KeyDown(0x06),
        MacroEvent::Delay(35),
        MacroEvent::KeyUp(0x06),
        MacroEvent::Delay(20),
        MacroEvent::KeyUp(0xe0),
        MacroEvent::Delay(120),
        MacroEvent::ButtonDown(MouseButton::Left),
        MacroEvent::Delay(30),
        MacroEvent::ButtonUp(MouseButton::Left),
    ];
    cfg.macros.push(Macro {
        name: "Copy & click".into(),
        events: ev,
    });
    cfg.macros.push(Macro {
        name: "Reload spam".into(),
        events: vec![
            MacroEvent::KeyDown(0x15),
            MacroEvent::Delay(40),
            MacroEvent::KeyUp(0x15),
        ],
    });
    cfg.buttons[8] = ButtonAction::Key {
        modifiers: Modifiers(Modifiers::LCTRL | Modifiers::LSHIFT),
        keys: [0x17, 0],
    };
    cfg.buttons[9] = ButtonAction::Macro {
        slot: 0,
        repeat: MacroRepeat::Times(1),
    };
    cfg.buttons[10] = ButtonAction::Media(tuxmouse_core::model::MediaKey::VolumeUp);
    cfg.buttons[11] = ButtonAction::FireButton {
        button: MouseButton::Left,
        count: 3,
        interval_ms: 40,
    };
}

pub fn fake_status() -> DeviceStatus {
    DeviceStatus {
        connection: Some(ConnectionMode::Wireless),
        online: true,
        battery_percent: Some(32),
        charging: Some(false),
        firmware_id: Some("2911".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_model_is_consistent() {
        assert_eq!(M811.buttons.len(), 16);
        let cfg = default_config(&M811);
        assert_eq!(cfg.buttons.len(), 16);
        assert_eq!(cfg.buttons[7], ButtonAction::Raw([0x50, 0x06, 0, 0]));
        for caps in M811.effects {
            assert_eq!(cfg.lighting.params[&caps.effect].colors.len(), caps.colors);
        }
    }
}
