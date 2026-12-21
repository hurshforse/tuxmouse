//! Lighting preview (Qt-free): what the LED zones of the illustration show
//! for an effect at time `t`. QML samples [`led_frame`] while the Buttons or
//! Lighting page is visible and the effect animates; otherwise it draws one
//! still frame (see [`still_time`]).

use serde_json::{Value, json};
use tuxmouse_core::model::{EffectParams, LightingEffect};

/// Colour currently shown by one LED zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LedPreview {
    /// Colour shown by the zone (0.0 ..= 1.0 per channel).
    pub color: (f64, f64, f64),
    /// 0.0 (off) ..= 1.0
    pub intensity: f64,
}

impl LedPreview {
    /// `#rrggbb` of the colour scaled by its intensity.
    pub fn hex(&self) -> String {
        let c = |v: f64| ((v * self.intensity).clamp(0.0, 1.0) * 255.0).round() as u8;
        format!(
            "#{:02x}{:02x}{:02x}",
            c(self.color.0),
            c(self.color.1),
            c(self.color.2)
        )
    }
}

fn hsv(h: f64, s: f64, v: f64) -> (f64, f64, f64) {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    match i as i32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    }
}

/// Whether an effect changes over time (needs the tick callback).
///
/// Colorful Tail, Stars Twinkle and Wave light nothing on the M811 firmware
/// (hardware-verified), so they preview as dark and static.
pub fn is_animated(e: LightingEffect) -> bool {
    matches!(
        e,
        LightingEffect::ColorfulStreaming
            | LightingEffect::Breathing
            | LightingEffect::Neon
            | LightingEffect::Flicker
    )
}

/// Animation rate of the preview for the effect's speed setting.
fn rate(p: Option<&EffectParams>, max_speed: u8) -> f64 {
    let speed = p.map(|p| f64::from(p.speed)).unwrap_or(2.0);
    0.25 + 0.35 * speed * 4.0 / f64::from(max_speed.max(1))
}

/// Time at which a still (non-animated) view samples the preview, chosen so
/// the LEDs are lit (Breathing is dark at t = 0).
pub fn still_time(effect: LightingEffect, p: Option<&EffectParams>, max_speed: u8) -> f64 {
    match effect {
        LightingEffect::Breathing => 0.5 / (rate(p, max_speed) * 0.5),
        _ => 0.0,
    }
}

/// Colours of the three LED zones (wheel ring, logo, side grid) at time `t`
/// as driven by the lighting effect. On the M811 the wheel ring is really the
/// DPI-stage indicator; [`MouseView`] replaces zone 0 with the active stage
/// colour, so only zones 1 (palm logo, rear) and 2 (side grid, front) matter
/// for the effect itself.
/// `brightness` is whether the effect has a brightness control; without one
/// the stored brightness value is ignored and the preview is at full level.
pub fn led_frame(
    effect: LightingEffect,
    p: Option<&EffectParams>,
    max_speed: u8,
    max_bri: u8,
    brightness: bool,
    t: f64,
) -> [LedPreview; 3] {
    let off = LedPreview {
        color: (0.0, 0.0, 0.0),
        intensity: 0.0,
    };
    let rate = rate(p, max_speed);
    let bri = p
        .filter(|_| brightness)
        .map(|p| (f64::from(p.brightness) + 1.0) / (f64::from(max_bri) + 1.0))
        .unwrap_or(1.0);
    let dir = if p.is_some_and(|p| p.reverse) {
        -1.0
    } else {
        1.0
    };
    let colors: Vec<(f64, f64, f64)> = p
        .map(|p| {
            p.colors
                .iter()
                .map(|c| {
                    (
                        f64::from(c.r) / 255.0,
                        f64::from(c.g) / 255.0,
                        f64::from(c.b) / 255.0,
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let col = |i: usize| {
        colors
            .get(i % colors.len().max(1))
            .copied()
            .unwrap_or((1.0, 0.2, 0.2))
    };
    let led = |c: (f64, f64, f64), i: f64| LedPreview {
        color: c,
        intensity: i.clamp(0.0, 1.0),
    };
    match effect {
        LightingEffect::Off
        | LightingEffect::ColorfulTail
        | LightingEffect::StarsTwinkle
        | LightingEffect::Wave => [off; 3],
        LightingEffect::ColorfulStreaming => {
            let h = dir * t * rate * 0.5;
            [
                led(hsv(h, 1.0, 1.0), bri),
                led(hsv(h + 0.33, 1.0, 1.0), bri),
                led(hsv(h + 0.66, 1.0, 1.0), bri),
            ]
        }
        LightingEffect::Steady => [led(col(0), bri); 3],
        LightingEffect::Breathing => {
            let period = 1.0 / (rate * 0.5);
            let idx = (t / period) as usize;
            let phase = (t / period).fract();
            let i = (phase * std::f64::consts::PI).sin().powi(2) * bri;
            [led(col(idx), i); 3]
        }
        // Whole-mouse hue shift: every zone shows the same, slowly turning hue.
        LightingEffect::Neon => {
            let h = t * rate * 0.15;
            [led(hsv(h, 1.0, 1.0), bri); 3]
        }
        // Static single-colour gradient, bright at the front, dark at the rear.
        LightingEffect::ColorfulSteady => {
            [led(col(0), bri), led(col(0), bri * 0.3), led(col(0), bri)]
        }
        // Blinking: on / off, alternating between the effect's colours.
        LightingEffect::Flicker => {
            let n = (t * 3.0).floor() as usize;
            let on = (t * 3.0).fract() < 0.5;
            // The stored Flicker "colours" read back as tiny values (02 03 04 /
            // 05 06 07 on a real mouse) that blink visibly on hardware, so they
            // are not plain RGB. Preview such near-black values with a hue.
            let c = col(n / 2);
            let c = if c.0.max(c.1).max(c.2) < 16.0 / 255.0 {
                hsv(n as f64 * 0.17, 0.85, 1.0)
            } else {
                c
            };
            [led(c, if on { bri } else { 0.0 }); 3]
        }
    }
}

/// One frame for QML: `{"logo": "#rrggbb", "keys": ..., "glow": ..., "glowStart": ...,
/// "level": [logo, keys]}`. Zone 1 (rear) lights the palm logo and the
/// underglow strip, zone 2 (front) the side-key numbers.
pub fn frame_json(
    effect: LightingEffect,
    p: Option<&EffectParams>,
    max_speed: u8,
    max_bri: u8,
    brightness: bool,
    t: f64,
) -> Value {
    let f = led_frame(effect, p, max_speed, max_bri, brightness, t);
    json!({
        "logo": f[1].hex(),
        "keys": f[2].hex(),
        // Streaming spans the neighbouring hues along the rear diffuser.
        "glowStart": if effect == LightingEffect::ColorfulStreaming { f[2].hex() } else { f[1].hex() },
        "glow": f[1].hex(),
        "level": [f[1].intensity, f[2].intensity],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rear_strip_tracks_the_effect() {
        let frame = |effect| frame_json(effect, None, 4, 4, true, 0.0);
        let streaming = frame(LightingEffect::ColorfulStreaming);
        assert_ne!(streaming["glowStart"], streaming["glow"]);
        for effect in [LightingEffect::Steady, LightingEffect::Off] {
            let f = frame(effect);
            assert_eq!(f["glowStart"], f["logo"]);
            assert_eq!(f["glow"], f["logo"]);
        }
    }

    #[test]
    fn static_effects_do_not_animate() {
        assert!(!is_animated(LightingEffect::Off));
        assert!(!is_animated(LightingEffect::Steady));
        assert!(!is_animated(LightingEffect::ColorfulSteady));
        assert!(!is_animated(LightingEffect::Wave));
        assert!(is_animated(LightingEffect::Neon));
        assert!(is_animated(LightingEffect::Flicker));
        let off = led_frame(LightingEffect::Off, None, 4, 4, true, 1.0);
        assert!(off.iter().all(|l| l.intensity == 0.0));
    }

    fn params(brightness: u8) -> EffectParams {
        EffectParams {
            brightness,
            ..Default::default()
        }
    }

    #[test]
    fn brightness_ignored_without_a_brightness_control() {
        let p = params(0);
        let dim = led_frame(LightingEffect::ColorfulStreaming, Some(&p), 4, 4, true, 0.0);
        assert!(dim[0].intensity < 0.3);
        let full = led_frame(
            LightingEffect::ColorfulStreaming,
            Some(&p),
            4,
            4,
            false,
            0.0,
        );
        assert!(full.iter().all(|l| l.intensity == 1.0));
    }

    #[test]
    fn unsupported_effects_are_dark() {
        for e in [
            LightingEffect::ColorfulTail,
            LightingEffect::StarsTwinkle,
            LightingEffect::Wave,
        ] {
            let f = led_frame(e, None, 4, 4, true, 0.7);
            assert!(f.iter().all(|l| l.intensity == 0.0), "{e:?}");
        }
    }

    #[test]
    fn neon_is_whole_mouse_and_flicker_blinks() {
        let n = led_frame(LightingEffect::Neon, None, 4, 4, true, 1.3);
        assert_eq!(n[1].color, n[2].color);
        let on = led_frame(LightingEffect::Flicker, None, 4, 4, true, 0.05);
        let off = led_frame(LightingEffect::Flicker, None, 4, 4, true, 0.25);
        assert!(on[1].intensity > 0.9 && off[1].intensity == 0.0);
    }

    #[test]
    fn colorful_steady_is_bright_front_dark_rear() {
        let f = led_frame(LightingEffect::ColorfulSteady, None, 4, 4, true, 0.0);
        assert!(f[2].intensity > f[1].intensity);
        assert_eq!(f[1].color, f[2].color);
    }

    #[test]
    fn frames_serialise_scaled_colours() {
        let off = frame_json(LightingEffect::Off, None, 4, 4, true, 0.0);
        assert_eq!(off["logo"], "#000000");
        let p = EffectParams {
            brightness: 4,
            colors: vec![tuxmouse_core::model::Rgb::new(255, 0, 0)],
            ..Default::default()
        };
        let red = frame_json(LightingEffect::Steady, Some(&p), 4, 4, true, 0.0);
        assert_eq!(red["keys"], "#ff0000");
        assert!(still_time(LightingEffect::Breathing, Some(&p), 4) > 0.0);
    }
}
