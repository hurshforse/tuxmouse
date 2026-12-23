//! The M811 model and a synthesised configuration for the hidden
//! `TUXMOUSE_GUI_FAKE=1` development path.
//!
//! Nothing in here talks to hardware.

use std::collections::BTreeMap;
use tuxmouse_core::caps::ModelInfo;
use tuxmouse_core::model::{
    ButtonAction, ConnectionMode, DeviceConfig, DeviceStatus, DpiSettings, DpiStage, EffectParams,
    Lighting, LightingEffect, Modifiers, MouseButton, PollingRate, Rgb,
};
pub use tuxmouse_hal::drivers::m811::info::M811;

/// The M811 model, as described by the HAL driver.
pub fn m811_model() -> &'static ModelInfo {
    &M811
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
    fn default_config_matches_the_model() {
        assert_eq!(M811.buttons.len(), 16);
        let cfg = default_config(&M811);
        assert_eq!(cfg.buttons.len(), 16);
        assert_eq!(cfg.buttons[7], ButtonAction::Raw([0x50, 0x06, 0, 0]));
        for caps in M811.effects {
            assert_eq!(cfg.lighting.params[&caps.effect].colors.len(), caps.colors);
        }
    }
}
