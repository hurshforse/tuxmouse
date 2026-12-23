//! Device-independent configuration model.
//!
//! These types describe *what* the user wants; drivers in `tuxmouse-hal`
//! translate them to and from model-specific wire formats. Everything here is
//! plain data: serialisable, comparable, and free of I/O.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Basics
// ---------------------------------------------------------------------------

/// 24-bit colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Rgb { r, g, b }
    }
    /// Well-known colour names (the M811 Steady quick picks), in that order.
    pub const NAMED: [(&'static str, Rgb); 7] = [
        ("red", Rgb::new(0xff, 0x00, 0x00)),
        ("green", Rgb::new(0x00, 0xff, 0x00)),
        ("blue", Rgb::new(0x00, 0x00, 0xff)),
        ("yellow", Rgb::new(0xff, 0xff, 0x00)),
        ("cyan", Rgb::new(0x00, 0xff, 0xff)),
        ("orange", Rgb::new(0xff, 0x80, 0x00)),
        ("magenta", Rgb::new(0xff, 0x00, 0xff)),
    ];
    /// Looks a colour up by (case-insensitive) name, see [`Rgb::NAMED`].
    pub fn from_name(s: &str) -> Option<Self> {
        let s = s.trim();
        Self::NAMED
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(s))
            .map(|(_, c)| *c)
    }
    /// The name of this colour if it is one of [`Rgb::NAMED`].
    pub fn name(self) -> Option<&'static str> {
        Self::NAMED
            .iter()
            .find(|(_, c)| *c == self)
            .map(|(n, _)| *n)
    }
    /// `#rrggbb`
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
    /// Parses `#rrggbb` or `rrggbb`.
    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.strip_prefix('#').unwrap_or(s);
        if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let p = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).ok();
        Some(Rgb::new(p(0)?, p(2)?, p(4)?))
    }
}

/// How the mouse is attached. Each connection mode keeps its own onboard
/// configuration on the M811.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConnectionMode {
    Wired,
    Wireless,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PollingRate {
    Hz125,
    Hz250,
    Hz500,
    Hz1000,
}

impl PollingRate {
    pub const ALL: [PollingRate; 4] = [
        PollingRate::Hz125,
        PollingRate::Hz250,
        PollingRate::Hz500,
        PollingRate::Hz1000,
    ];
    pub fn hz(self) -> u32 {
        match self {
            PollingRate::Hz125 => 125,
            PollingRate::Hz250 => 250,
            PollingRate::Hz500 => 500,
            PollingRate::Hz1000 => 1000,
        }
    }
}

// ---------------------------------------------------------------------------
// DPI
// ---------------------------------------------------------------------------

/// One DPI stage. `y` is only meaningful when [`DpiSettings::xy_independent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiStage {
    pub x: u32,
    pub y: u32,
    /// Indicator colour shown when this stage is selected.
    pub color: Rgb,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiSettings {
    /// Enabled stages in cycling order (1 ..= `DpiLimits::max_stages`).
    pub stages: Vec<DpiStage>,
    /// Index into `stages` of the active stage.
    pub current: usize,
    pub xy_independent: bool,
}

/// Model-specific DPI constraints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpiLimits {
    pub min: u32,
    pub max: u32,
    pub step: u32,
    pub max_stages: usize,
}

impl DpiLimits {
    pub fn is_valid(&self, dpi: u32) -> bool {
        dpi >= self.min && dpi <= self.max && dpi % self.step == 0
    }
    /// Rounds to the nearest valid value.
    pub fn snap(&self, dpi: u32) -> u32 {
        let dpi = dpi.clamp(self.min, self.max);
        let snapped = ((dpi + self.step / 2) / self.step) * self.step;
        snapped.clamp(self.min, self.max)
    }
}

// ---------------------------------------------------------------------------
// Lighting
// ---------------------------------------------------------------------------

/// Lighting effects offered by the vendor software (text.xml order).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum LightingEffect {
    ColorfulStreaming,
    Steady,
    Breathing,
    ColorfulTail,
    Neon,
    ColorfulSteady,
    Flicker,
    StarsTwinkle,
    Wave,
    Off,
}

impl LightingEffect {
    pub const ALL: [LightingEffect; 10] = [
        LightingEffect::ColorfulStreaming,
        LightingEffect::Steady,
        LightingEffect::Breathing,
        LightingEffect::ColorfulTail,
        LightingEffect::Neon,
        LightingEffect::ColorfulSteady,
        LightingEffect::Flicker,
        LightingEffect::StarsTwinkle,
        LightingEffect::Wave,
        LightingEffect::Off,
    ];
    pub fn label(self) -> &'static str {
        match self {
            LightingEffect::ColorfulStreaming => "Colorful Streaming",
            LightingEffect::Steady => "Steady",
            LightingEffect::Breathing => "Breathing",
            LightingEffect::ColorfulTail => "Colorful Tail",
            LightingEffect::Neon => "Neon",
            LightingEffect::ColorfulSteady => "Colorful Steady",
            LightingEffect::Flicker => "Flicker",
            LightingEffect::StarsTwinkle => "Stars Twinkle",
            LightingEffect::Wave => "Wave",
            LightingEffect::Off => "Off",
        }
    }
}

/// Which parameters an effect supports on a given model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct EffectCaps {
    pub effect: LightingEffect,
    pub speed: bool,
    pub brightness: bool,
    pub direction: bool,
    /// Number of user-selectable colours (0 = effect picks its own colours).
    pub colors: usize,
    /// Quick picks offered for the effect's colour (empty = none). Any RGB is allowed.
    pub presets: &'static [Rgb],
    /// The effect takes 1..=`colors` colours; otherwise exactly `colors`.
    pub variable_colors: bool,
    /// How well this effect is verified on real hardware (for UI badges).
    pub status: crate::caps::FeatureStatus,
}

/// Parameters stored for one effect. The device remembers parameters for
/// every effect independently, so switching effects does not lose settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct EffectParams {
    /// 0 (slowest) ..= `LightingLimits::max_speed`.
    pub speed: u8,
    /// 0 (dimmest) ..= `LightingLimits::max_brightness`.
    pub brightness: u8,
    pub reverse: bool,
    pub colors: Vec<Rgb>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LightingLimits {
    pub max_speed: u8,
    pub max_brightness: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lighting {
    pub effect: LightingEffect,
    /// Parameters per effect (only effects the model supports are present).
    pub params: std::collections::BTreeMap<LightingEffect, EffectParams>,
}

impl Lighting {
    pub fn active_params(&self) -> Option<&EffectParams> {
        self.params.get(&self.effect)
    }
}

// ---------------------------------------------------------------------------
// Buttons
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

/// Keyboard modifier bitmask, HID boot-protocol layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
pub struct Modifiers(pub u8);

impl Modifiers {
    pub const LCTRL: u8 = 0x01;
    pub const LSHIFT: u8 = 0x02;
    pub const LALT: u8 = 0x04;
    pub const LSUPER: u8 = 0x08;
    pub const RCTRL: u8 = 0x10;
    pub const RSHIFT: u8 = 0x20;
    pub const RALT: u8 = 0x40;
    pub const RSUPER: u8 = 0x80;
}

/// Consumer-page multimedia / application-launch functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MediaKey {
    PlayPause,
    Stop,
    Previous,
    Next,
    VolumeUp,
    VolumeDown,
    Mute,
    MediaPlayer,
    Email,
    Calculator,
    MyComputer,
    WebHome,
    WebSearch,
    WebRefresh,
    WebStop,
    WebForward,
    WebBack,
    WebFavorites,
}

/// Firmware-level special functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SpecialFunction {
    DpiCycle,
    DpiUp,
    DpiDown,
    /// Holds the DPI at the given value while pressed ("sniper").
    DpiLock(u32),
    LightingToggle,
    LightingCycle,
    PollingRateCycle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MacroRepeat {
    /// Play the macro N times (1 ..= 255).
    Times(u8),
    /// Repeat while the button is held.
    WhileHeld,
    /// Repeat until any button/key is pressed.
    UntilAnyPress,
}

/// What a physical button does.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ButtonAction {
    Mouse(MouseButton),
    ScrollUp,
    ScrollDown,
    /// Multi-click of a mouse button (double = 2, triple = 3).
    MultiClick {
        button: MouseButton,
        count: u8,
        interval_ms: u8,
    },
    /// Repeated presses of a button while held ("fire key").
    FireButton {
        button: MouseButton,
        count: u8,
        interval_ms: u8,
    },
    /// Key with optional modifiers; `keys` are HID keyboard usages (0 = none).
    Key {
        modifiers: Modifiers,
        keys: [u8; 2],
    },
    /// Repeated keyboard key while held.
    FireKey {
        key: u8,
        count: u8,
        interval_ms: u8,
    },
    Media(MediaKey),
    Special(SpecialFunction),
    /// Runs onboard macro `slot` (0-based index into the profile's macro list).
    Macro {
        slot: u8,
        repeat: MacroRepeat,
    },
    Disabled,
    /// A code this version does not understand; preserved verbatim.
    Raw([u8; 4]),
}

/// Physical button identity on a model (index into the model's button list).
pub type ButtonSlot = usize;

// ---------------------------------------------------------------------------
// Macros
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MacroEvent {
    /// HID keyboard usage.
    KeyDown(u8),
    KeyUp(u8),
    ButtonDown(MouseButton),
    ButtonUp(MouseButton),
    /// Pause in milliseconds.
    Delay(u32),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    pub name: String,
    pub events: Vec<MacroEvent>,
}

// ---------------------------------------------------------------------------
// Whole configuration
// ---------------------------------------------------------------------------

/// Everything stored on the mouse for one connection mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceConfig {
    pub polling_rate: PollingRate,
    pub dpi: DpiSettings,
    pub lighting: Lighting,
    /// One action per physical button, indexed by [`ButtonSlot`].
    pub buttons: Vec<ButtonAction>,
    /// Onboard macros referenced by [`ButtonAction::Macro`].
    pub macros: Vec<Macro>,
}

/// Live, read-only device state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct DeviceStatus {
    pub connection: Option<ConnectionMode>,
    /// `false` when the dongle is present but the mouse is asleep/off.
    pub online: bool,
    pub battery_percent: Option<u8>,
    pub charging: Option<bool>,
    /// Device identification string (PSD), e.g. "2911".
    pub firmware_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colours_require_hex_digits() {
        assert_eq!(Rgb::from_hex("#ff8000"), Some(Rgb::new(255, 128, 0)));
        assert_eq!(Rgb::from_hex("FF8000"), Some(Rgb::new(255, 128, 0)));
        for bad in ["+f+f+f", "#+f+f+f", "ééé"] {
            assert_eq!(Rgb::from_hex(bad), None, "{bad}");
        }
    }
}
