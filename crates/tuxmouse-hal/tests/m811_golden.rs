//! Golden tests for the M811 codec against the read-only hardware dump.

use tuxmouse_core::model::*;
use tuxmouse_hal::HalError;
use tuxmouse_hal::drivers::m811::codec::*;
use tuxmouse_hal::drivers::m811::info::M811;

fn hex(s: &str) -> Vec<u8> {
    s.split_whitespace()
        .map(|t| u8::from_str_radix(t, 16).unwrap())
        .collect()
}
fn general_raw() -> Vec<u8> {
    hex(include_str!("fixtures/m811_002f_general.hex"))[8..].to_vec()
}
fn matrix_raw() -> Vec<u8> {
    hex(include_str!("fixtures/m811_002f_matrix.hex"))[8..].to_vec()
}
fn diff(a: &[u8], b: &[u8]) -> Vec<usize> {
    assert_eq!(a.len(), b.len());
    (0..a.len()).filter(|&i| a[i] != b[i]).collect()
}
fn assert_diff_within(a: &[u8], b: &[u8], allowed: &[usize]) {
    let d = diff(a, b);
    assert!(
        d.iter().all(|i| allowed.contains(i) || *i == 0x90),
        "unexpected changed offsets {d:?}, allowed {allowed:?}"
    );
}
fn decode(raw: &[u8]) -> (PollingRate, DpiSettings, Lighting) {
    decode_general(raw).unwrap()
}

#[test]
fn fixture_decodes_to_hardware_values() {
    let raw = general_raw();
    assert_eq!(raw.len(), GENERAL_LEN);
    let (rate, dpi, light) = decode(&raw);
    assert_eq!(rate, PollingRate::Hz125);
    assert_eq!(
        dpi.stages.iter().map(|s| s.x).collect::<Vec<_>>(),
        [1000, 2000, 4000, 8000, 26000]
    );
    assert_eq!(dpi.current, 0);
    assert!(!dpi.xy_independent);
    assert!(dpi.stages.iter().all(|s| s.x == s.y));
    assert_eq!(dpi.stages[0].color, Rgb::new(255, 0, 0));
    assert_eq!(dpi.stages[1].color, Rgb::new(0, 0, 255));
    assert_eq!(light.effect, LightingEffect::ColorfulStreaming);
    let p = &light.params[&LightingEffect::ColorfulStreaming];
    assert_eq!((p.speed, p.brightness, p.reverse), (2, 4, false));
    assert_eq!(light.params[&LightingEffect::Breathing].colors.len(), 7);
    assert_eq!(
        light.params[&LightingEffect::Steady].colors,
        vec![Rgb::new(255, 0, 0)]
    );
    // Only effects the model offers carry parameters (no Tail/Stars/Wave/Colorful Steady).
    assert_eq!(light.params.len(), 6);
    assert!(!light.params.contains_key(&LightingEffect::Wave));
    assert!(!light.params.contains_key(&LightingEffect::ColorfulSteady));
}

#[test]
fn general_no_change_differs_only_in_markers() {
    let raw = general_raw();
    let (rate, dpi, light) = decode(&raw);
    let out = encode_general(&raw, rate, &dpi, &light).unwrap();
    // The dump has B[0]=0x64 already, B[0x90] reads 0x03 but is written as 0xA5.
    assert_eq!(diff(&raw, &out), vec![0x90]);
    assert_eq!(out[0], 0x64);
    assert_eq!(out[0x90], 0xA5);
    assert!(general_equivalent(&raw, &out));
}

#[test]
fn markers_applied_even_if_raw_lacks_them() {
    let mut raw = general_raw();
    raw[0] = 0x00;
    let (rate, dpi, light) = decode(&raw);
    let out = encode_general(&raw, rate, &dpi, &light).unwrap();
    assert_eq!(diff(&raw, &out), vec![0, 0x90]);
}

#[test]
fn polling_rate_edit_touches_only_rate_byte() {
    let raw = general_raw();
    let (_, dpi, light) = decode(&raw);
    for (rate, code) in [
        (PollingRate::Hz250, 2),
        (PollingRate::Hz500, 3),
        (PollingRate::Hz1000, 4),
        (PollingRate::Hz125, 1),
    ] {
        let out = encode_general(&raw, rate, &dpi, &light).unwrap();
        assert_eq!(out[2] & 0x0f, code);
        let d = diff(&raw, &out);
        assert!(d.iter().all(|i| [2usize, 0x90].contains(i)), "{d:?}");
        assert_eq!(decode(&out).0, rate);
    }
}

#[test]
fn dpi_edits_roundtrip() {
    let raw = general_raw();
    let (rate, mut dpi, light) = decode(&raw);
    dpi.stages[0].x = 1600;
    dpi.stages[0].y = 1600;
    dpi.current = 2;
    let out = encode_general(&raw, rate, &dpi, &light).unwrap();
    assert_eq!(out[3], 0x35); // current 3 of 5
    assert_eq!(u16::from_le_bytes([out[5], out[6]]), 31); // 1600/50-1
    let d = diff(&raw, &out);
    assert!(d.iter().all(|i| [3usize, 5, 6, 0x90].contains(i)), "{d:?}");
    assert_eq!(decode(&out).1, dpi);

    // Shrink to 2 stages: unused X codes are cleared, colours of dropped stages are kept.
    dpi.stages.truncate(2);
    dpi.current = 1;
    let out = encode_general(&raw, rate, &dpi, &light).unwrap();
    assert_eq!(out[3], 0x22);
    assert_eq!(&out[9..15], &[0; 6]);
    assert_eq!(&out[37..61], &raw[37..61]);
    assert_eq!(decode(&out).1, dpi);

    // Grow to 8 stages with new colours.
    let mut dpi8 = decode(&raw).1;
    for i in 0..3 {
        dpi8.stages.push(DpiStage {
            x: 400 + 50 * i,
            y: 400 + 50 * i,
            color: Rgb::new(i as u8, 2, 3),
        });
    }
    dpi8.current = 7;
    let out = encode_general(&raw, rate, &dpi8, &light).unwrap();
    assert_eq!(out[3], 0x88);
    assert_eq!(decode(&out).1, dpi8);
    // X codes 6..8 (bytes 15..21) and colours 6..8 (bytes 52..61) plus the stage byte.
    let allowed: Vec<usize> = std::iter::once(3)
        .chain(15..21)
        .chain(37 + 15..37 + 24)
        .collect();
    assert_diff_within(&raw, &out, &allowed);
}

#[test]
fn dpi_extremes() {
    let raw = general_raw();
    let (rate, mut dpi, light) = decode(&raw);
    dpi.stages[0].x = 50;
    dpi.stages[0].y = 50;
    dpi.stages[1].x = 26000;
    dpi.stages[1].y = 26000;
    let out = encode_general(&raw, rate, &dpi, &light).unwrap();
    assert_eq!(u16::from_le_bytes([out[5], out[6]]), 0);
    assert_eq!(u16::from_le_bytes([out[7], out[8]]), 519);
    assert_eq!(decode(&out).1, dpi);
}

#[test]
fn xy_independent_path() {
    let raw = general_raw();
    let (rate, mut dpi, light) = decode(&raw);
    dpi.xy_independent = true;
    for (i, s) in dpi.stages.iter_mut().enumerate() {
        s.y = 500 + 100 * i as u32;
    }
    let out = encode_general(&raw, rate, &dpi, &light).unwrap();
    assert_eq!(out[2] & 0x80, 0x80);
    assert_eq!(out[2] & 0x0f, 1);
    assert_eq!(u16::from_le_bytes([out[21], out[22]]), 9); // 500/50-1
    assert_eq!(u16::from_le_bytes([out[23], out[24]]), 11);
    let back = decode(&out).1;
    assert_eq!(back, dpi);
    // Switch back to linked: flag cleared, Y table left as it was, y mirrors x again.
    let mut linked = back.clone();
    linked.xy_independent = false;
    let out2 = encode_general(&out, rate, &linked, &light).unwrap();
    assert_eq!(out2[2] & 0x80, 0);
    assert_eq!(&out2[21..37], &out[21..37]);
    let d = decode(&out2).1;
    assert!(d.stages.iter().all(|s| s.x == s.y));
    // Y is validated when independent.
    let mut bad = dpi.clone();
    bad.stages[0].y = 75;
    assert!(matches!(
        encode_general(&raw, rate, &bad, &light),
        Err(HalError::InvalidInput(_))
    ));
    // but ignored (mirrored) when linked
    let mut ignored = decode(&raw).1;
    ignored.stages[0].y = 75;
    let out3 = encode_general(&raw, rate, &ignored, &light).unwrap();
    assert_eq!(diff(&raw, &out3), vec![0x90]);
}

#[test]
fn invalid_dpi_input_rejected() {
    let raw = general_raw();
    let (rate, dpi, light) = decode(&raw);
    let enc = |d: &DpiSettings| encode_general(&raw, rate, d, &light);
    let mut d = dpi.clone();
    d.stages[0].x = 1025; // not a multiple of 50
    assert!(matches!(enc(&d), Err(HalError::InvalidInput(_))));
    d.stages[0].x = 0;
    assert!(matches!(enc(&d), Err(HalError::InvalidInput(_))));
    d.stages[0].x = 26050;
    assert!(matches!(enc(&d), Err(HalError::InvalidInput(_))));
    let mut d = dpi.clone();
    d.stages.clear();
    assert!(matches!(enc(&d), Err(HalError::InvalidInput(_))));
    let mut d = dpi.clone();
    while d.stages.len() < 9 {
        d.stages.push(d.stages[0]);
    }
    assert!(matches!(enc(&d), Err(HalError::InvalidInput(_))));
    let mut d = dpi.clone();
    d.current = 5;
    assert!(matches!(enc(&d), Err(HalError::InvalidInput(_))));
    // Invalid input is rejected even if nothing else changed (never silently clamped).
    let mut d = dpi;
    d.current = 99;
    assert!(enc(&d).is_err());
}

#[test]
fn stage_byte_packing() {
    let raw = general_raw();
    let (rate, dpi, light) = decode(&raw);
    for n in 1..=8usize {
        for cur in 0..n {
            let mut d = dpi.clone();
            while d.stages.len() < n {
                d.stages.push(d.stages[0]);
            }
            d.stages.truncate(n);
            d.current = cur;
            let out = encode_general(&raw, rate, &d, &light).unwrap();
            assert_eq!(out[3], (((cur + 1) as u8) << 4) | n as u8);
            assert_eq!(decode(&out).1, d);
        }
    }
}

#[test]
fn lighting_effect_and_param_edits() {
    let raw = general_raw();
    let (rate, dpi, light) = decode(&raw);

    // Effect change only touches B[0x3d].
    let mut l = light.clone();
    l.effect = LightingEffect::Neon;
    let out = encode_general(&raw, rate, &dpi, &l).unwrap();
    assert_eq!(out[0x3d], 5);
    assert_eq!(diff(&raw, &out), vec![0x3d, 0x90]);
    assert_eq!(decode(&out).2.effect, LightingEffect::Neon);

    // Modes 4/8/9 render nothing: selecting them is refused, but a device that reports one
    // still decodes (and an unchanged mode byte is left alone).
    for e in [
        LightingEffect::ColorfulTail,
        LightingEffect::StarsTwinkle,
        LightingEffect::Wave,
    ] {
        let mut l = light.clone();
        l.effect = e;
        assert!(
            matches!(
                encode_general(&raw, rate, &dpi, &l),
                Err(HalError::Unsupported(_))
            ),
            "{e:?}"
        );
    }
    let mut nine = raw.clone();
    nine[0x3d] = 9;
    let (r9, d9, l9) = decode(&nine);
    assert_eq!(l9.effect, LightingEffect::Wave);
    assert_eq!(encode_general(&nine, r9, &d9, &l9).unwrap()[0x3d], 9);

    // Off encodes mode 0; decode treats 0 and 10 as off.
    l.effect = LightingEffect::Off;
    let out = encode_general(&raw, rate, &dpi, &l).unwrap();
    assert_eq!(out[0x3d], 0);
    let mut ten = raw.clone();
    ten[0x3d] = 10;
    assert_eq!(decode(&ten).2.effect, LightingEffect::Off);
    let (r2, d2, l2) = decode(&ten);
    let out = encode_general(&ten, r2, &d2, &l2).unwrap();
    assert_eq!(
        out[0x3d], 10,
        "unchanged effect must not rewrite the mode byte"
    );

    // Per-effect params.
    let mut l = light.clone();
    {
        let p = l
            .params
            .get_mut(&LightingEffect::ColorfulStreaming)
            .unwrap();
        p.speed = 4;
        p.brightness = 1;
        p.reverse = true;
    }
    let out = encode_general(&raw, rate, &dpi, &l).unwrap();
    assert_eq!(out[0x3e], 0x14);
    assert_eq!(out[0x3f], 1);
    assert_eq!(decode(&out).2, l);
    assert_diff_within(&raw, &out, &[0x3e, 0x3f]);

    let mut l = light.clone();
    l.params.get_mut(&LightingEffect::Breathing).unwrap().colors =
        vec![Rgb::new(1, 2, 3), Rgb::new(4, 5, 6)];
    let out = encode_general(&raw, rate, &dpi, &l).unwrap();
    assert_eq!(out[0x45], 2);
    assert_eq!(&out[0x46..0x4c], &[1, 2, 3, 4, 5, 6]);
    assert_eq!(decode(&out).2, l);
    assert_diff_within(&raw, &out, &[0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x4b]);

    let mut l = light.clone();
    l.params
        .get_mut(&LightingEffect::Steady)
        .unwrap()
        .brightness = 2;
    l.params.get_mut(&LightingEffect::Steady).unwrap().colors = vec![Rgb::new(0xff, 0x80, 0)];
    l.params.get_mut(&LightingEffect::Flicker).unwrap().colors =
        vec![Rgb::new(1, 1, 1), Rgb::new(2, 2, 2)];
    let out = encode_general(&raw, rate, &dpi, &l).unwrap();
    assert_eq!(decode(&out).2, l);
    // brightness 2, orange in list entry 0; bytes 0x41..0x43 are never written.
    assert_eq!(out[0x40], 0x20);
    assert_eq!(&out[0x5e..0x61], &[0xff, 0x80, 0]);
    assert_eq!(&out[0x41..0x44], &raw[0x41..0x44]);
    let mut allowed = vec![0x40];
    allowed.extend(0x5e..0x5e + 15);
    allowed.extend(0x7d..0x7d + 6);
    assert_diff_within(&raw, &out, &allowed);

    // Each single-field edit touches only its own bytes.
    let single = |e: LightingEffect, f: &dyn Fn(&mut EffectParams)| {
        let mut l = light.clone();
        f(l.params.get_mut(&e).unwrap());
        encode_general(&raw, rate, &dpi, &l).unwrap()
    };
    let out = single(LightingEffect::ColorfulStreaming, &|p| {
        p.speed = (p.speed + 1) % 4
    });
    assert_diff_within(&raw, &out, &[0x3e]);
    let out = single(LightingEffect::Steady, &|p| p.brightness = 3);
    assert_diff_within(&raw, &out, &[0x40]);
    let out = single(LightingEffect::Breathing, &|p| {
        p.colors = vec![Rgb::new(9, 9, 9)]
    });
    assert_diff_within(&raw, &out, &[0x45, 0x46, 0x47, 0x48]);
    let out = single(LightingEffect::Neon, &|p| p.speed = 2);
    assert_diff_within(&raw, &out, &[0x5c]);
    let out = single(LightingEffect::Flicker, &|p| {
        p.colors = vec![Rgb::new(5, 5, 5); 2]
    });
    assert_diff_within(&raw, &out, &(0x7d..0x7d + 6).collect::<Vec<_>>());
}

#[test]
fn custom_steady_colour_goes_to_list_entry_zero() {
    let mut raw = general_raw();
    raw[0x40] = 0x42; // brightness 4, list entry 2 (blue)
    let (rate, dpi, mut light) = decode(&raw);
    let p = light.params.get_mut(&LightingEffect::Steady).unwrap();
    assert_eq!(p.colors, [Rgb::new(0, 0, 255)]);
    p.colors = vec![Rgb::new(0xff, 0x28, 0x6e)];
    let out = encode_general(&raw, rate, &dpi, &light).unwrap();
    let mut expected = raw.clone();
    expected[0x40] = 0x40;
    expected[0x5e..0x61].copy_from_slice(&[0xff, 0x28, 0x6e]);
    expected[0x90] = 0xA5;
    assert_eq!(out, expected);
    assert_eq!(decode(&out).2, light);
}

#[test]
fn steady_brightness_change_keeps_index_and_list() {
    // Index 7 reads as the seventh (last listed) entry, magenta.
    for (idx, colour) in [
        (2, Rgb::new(0, 0, 255)),
        (5, Rgb::new(0xff, 0x46, 0)),
        (7, Rgb::new(255, 0, 255)),
    ] {
        let mut raw = general_raw();
        raw[0x40] = 0x40 | idx;
        let (rate, dpi, mut light) = decode(&raw);
        let p = light.params.get_mut(&LightingEffect::Steady).unwrap();
        assert_eq!(p.colors, [colour]);
        p.brightness = 1;
        let out = encode_general(&raw, rate, &dpi, &light).unwrap();
        assert_eq!(out[0x40], 0x10 | idx);
        assert_diff_within(&raw, &out, &[0x40]);
    }
}

#[test]
fn invalid_lighting_rejected() {
    let raw = general_raw();
    let (rate, dpi, light) = decode(&raw);
    let try_edit = |f: &dyn Fn(&mut Lighting)| {
        let mut l = light.clone();
        f(&mut l);
        encode_general(&raw, rate, &dpi, &l)
    };
    let cs = LightingEffect::ColorfulStreaming;
    assert!(try_edit(&|l| l.params.get_mut(&cs).unwrap().speed = 5).is_err());
    assert!(try_edit(&|l| l.params.get_mut(&cs).unwrap().brightness = 5).is_err());
    // Neon has no brightness; Steady has no speed; Wave no direction.
    assert!(
        try_edit(&|l| l.params.get_mut(&LightingEffect::Neon).unwrap().brightness = 1).is_err()
    );
    assert!(try_edit(&|l| l.params.get_mut(&LightingEffect::Steady).unwrap().speed = 1).is_err());
    assert!(
        try_edit(&|l| l.params.get_mut(&LightingEffect::Neon).unwrap().reverse = true).is_err()
    );
    // Steady takes exactly one colour, of any value.
    assert!(
        try_edit(
            &|l| l.params.get_mut(&LightingEffect::Steady).unwrap().colors =
                vec![Rgb::new(9, 8, 7); 2]
        )
        .is_err()
    );
    assert!(
        try_edit(
            &|l| l.params.get_mut(&LightingEffect::Steady).unwrap().colors =
                vec![Rgb::new(9, 8, 7)]
        )
        .is_ok()
    );
    assert!(
        try_edit(&|l| l.params.get_mut(&LightingEffect::Breathing).unwrap().colors = vec![])
            .is_err()
    );
    assert!(
        try_edit(
            &|l| l.params.get_mut(&LightingEffect::Breathing).unwrap().colors =
                vec![Rgb::default(); 8]
        )
        .is_err()
    );
    assert!(
        try_edit(
            &|l| l.params.get_mut(&LightingEffect::Flicker).unwrap().colors =
                vec![Rgb::default(); 3]
        )
        .is_err()
    );
}

#[test]
fn invalid_raw_blocks_rejected() {
    let good = general_raw();
    assert!(validate_general(&good).is_ok());
    let mut b = good.clone();
    b[1] = 0x16;
    assert!(validate_general(&b).is_err());
    let mut b = good.clone();
    b[2] = 0x00;
    assert!(validate_general(&b).is_err());
    b[2] = 0x05;
    assert!(validate_general(&b).is_err());
    let mut b = good.clone();
    b[3] = 0x00;
    assert!(validate_general(&b).is_err());
    b[3] = 0x69; // current 6 of 9
    assert!(validate_general(&b).is_err());
    b[3] = 0x35 | 0x40; // current 7 of 5
    assert!(validate_general(&b).is_err());
    let mut b = good.clone();
    b[5] = 0xff;
    b[6] = 0xff;
    assert!(validate_general(&b).is_err());
    assert!(validate_general(&good[..100]).is_err());
    assert!(decode_general(&b).is_err());
    assert!(encode_general(&b, PollingRate::Hz125, &decode(&good).1, &decode(&good).2).is_err());
}

#[test]
fn matrix_fixture_decodes() {
    let raw = matrix_raw();
    let acts = decode_matrix(&raw).unwrap();
    assert_eq!(acts.len(), 16);
    assert_eq!(acts[0], ButtonAction::Mouse(MouseButton::Left));
    assert_eq!(acts[1], ButtonAction::Mouse(MouseButton::Right));
    assert_eq!(acts[2], ButtonAction::Mouse(MouseButton::Middle));
    assert_eq!(acts[3], ButtonAction::Mouse(MouseButton::Back));
    assert_eq!(acts[4], ButtonAction::Mouse(MouseButton::Forward));
    assert_eq!(acts[5], ButtonAction::Special(SpecialFunction::DpiUp));
    assert_eq!(acts[6], ButtonAction::Special(SpecialFunction::DpiDown));
    assert_eq!(acts[7], ButtonAction::Raw([0x50, 0x06, 0, 0]));
    for i in 0..8 {
        assert_eq!(
            acts[8 + i],
            ButtonAction::Key {
                modifiers: Modifiers(0),
                keys: [0x1e + i as u8, 0]
            }
        );
    }
    // Factory defaults of the model equal the dump.
    for (i, b) in M811.buttons.iter().enumerate() {
        assert_eq!((b.default_action)(), acts[i], "button {i}");
    }
}

#[test]
fn matrix_no_change_roundtrip() {
    let raw = matrix_raw();
    let acts = decode_matrix(&raw).unwrap();
    let wired = encode_matrix(&raw, &acts, false).unwrap();
    assert_eq!(wired, raw);
    let dongle = encode_matrix(&raw, &acts, true).unwrap();
    assert_eq!(dongle.len(), 81);
    assert_eq!(&dongle[..80], &raw[..]);
    assert_eq!(dongle[80], 0xA5);
}

#[test]
fn matrix_edits_roundtrip_and_preserve_unknown() {
    let mut raw = matrix_raw();
    raw[64..68].copy_from_slice(&[0xAA, 1, 2, 3]); // unknown position 16 must survive
    raw[28..32].copy_from_slice(&[0x50, 0x00, 0, 0]); // a "50 00" disable stays 50 00 when unchanged
    let mut acts = decode_matrix(&raw).unwrap();
    assert_eq!(acts[7], ButtonAction::Disabled);
    acts[0] = ButtonAction::Key {
        modifiers: Modifiers(Modifiers::LCTRL | Modifiers::LSHIFT),
        keys: [0x05, 0],
    };
    acts[1] = ButtonAction::MultiClick {
        button: MouseButton::Left,
        count: 2,
        interval_ms: 50,
    };
    acts[2] = ButtonAction::Special(SpecialFunction::DpiLock(800));
    acts[3] = ButtonAction::Macro {
        slot: 4,
        repeat: MacroRepeat::Times(2),
    };
    acts[4] = ButtonAction::ScrollDown;
    acts[5] = ButtonAction::Special(SpecialFunction::LightingToggle);
    acts[6] = ButtonAction::Disabled;
    acts[8] = ButtonAction::FireKey {
        key: 0x04,
        count: 5,
        interval_ms: 30,
    };
    let out = encode_matrix(&raw, &acts, true).unwrap();
    assert_eq!(&out[0..4], &[0x21, 0x03, 0x05, 0x00]);
    assert_eq!(&out[4..8], &[0x31, 0x01, 0x32, 0x02]);
    assert_eq!(&out[8..12], &[0x42, 15, 0, 0]);
    assert_eq!(&out[12..16], &[0x70, 5, 1, 2]);
    assert_eq!(&out[16..20], &[0x12, 0xff, 0, 0]);
    assert_eq!(&out[20..24], &[0x50, 0x02, 0, 0]);
    assert_eq!(&out[24..28], &[0x50, 0x01, 0, 0]);
    assert_eq!(&out[28..32], &[0x50, 0x00, 0, 0]);
    assert_eq!(&out[64..68], &[0xAA, 1, 2, 3]);
    assert_eq!(decode_matrix(&out).unwrap(), acts);
}

#[test]
fn matrix_unsupported_and_invalid() {
    let raw = matrix_raw();
    let base = decode_matrix(&raw).unwrap();
    let with = |a: ButtonAction| {
        let mut v = base.clone();
        v[0] = a;
        encode_matrix(&raw, &v, true)
    };
    // confirmed encodings now succeed
    for a in [
        ButtonAction::Media(MediaKey::Mute),
        ButtonAction::Special(SpecialFunction::LightingCycle),
        ButtonAction::Special(SpecialFunction::PollingRateCycle),
    ] {
        let out = with(a.clone()).unwrap();
        assert_eq!(decode_matrix(&out).unwrap()[0], a);
    }
    assert_eq!(
        &with(ButtonAction::Media(MediaKey::VolumeUp)).unwrap()[..4],
        &[0x21, 0, 0xED, 0]
    );
    // Keys without a Linux keyboard usage keep the vendor consumer bitmap (Windows only).
    assert_eq!(
        &with(ButtonAction::Media(MediaKey::Email)).unwrap()[..4],
        &[0x22, 0, 0x10, 0]
    );
    assert_eq!(
        &with(ButtonAction::Special(SpecialFunction::LightingCycle)).unwrap()[..4],
        &[0x50, 0x07, 0, 0]
    );
    assert_eq!(
        &with(ButtonAction::Special(SpecialFunction::PollingRateCycle)).unwrap()[..4],
        &[0x50, 0x04, 0, 0]
    );
    assert!(matches!(
        with(ButtonAction::FireButton {
            button: MouseButton::Left,
            count: 3,
            interval_ms: 20
        }),
        Err(HalError::Unsupported(_))
    ));
    assert!(matches!(
        with(ButtonAction::Macro {
            slot: 20,
            repeat: MacroRepeat::WhileHeld
        }),
        Err(HalError::InvalidInput(_))
    ));
    assert!(matches!(
        with(ButtonAction::Special(SpecialFunction::DpiLock(1025))),
        Err(HalError::InvalidInput(_))
    ));
    assert!(encode_matrix(&raw, &base[..15], true).is_err());
}

#[test]
fn dpi_lock_code_math() {
    assert_eq!(
        encode_action(&ButtonAction::Special(SpecialFunction::DpiLock(50))).unwrap(),
        [0x42, 0, 0, 0]
    );
    assert_eq!(
        encode_action(&ButtonAction::Special(SpecialFunction::DpiLock(12800))).unwrap(),
        [0x42, 255, 0, 0]
    );
    assert_eq!(
        decode_action([0x42, 19, 0, 0]),
        ButtonAction::Special(SpecialFunction::DpiLock(1000))
    );
}

#[test]
fn raw_codes_must_have_been_observed() {
    let raw = matrix_raw();
    let base = decode_matrix(&raw).unwrap();
    let with = |a: ButtonAction| {
        let mut v = base.clone();
        v[0] = a;
        encode_matrix(&raw, &v, true)
    };
    // Unseen 0x50 sub-code, arbitrary 0x70 combination, all-zero: refused.
    assert!(matches!(
        with(ButtonAction::Raw([0x50, 0x08, 0, 0])),
        Err(HalError::Unsupported(_))
    ));
    assert!(matches!(
        with(ButtonAction::Raw([0x70, 0x01, 0x03, 0x09])),
        Err(HalError::Unsupported(_))
    ));
    // Moving the observed 50 06 to another position is fine.
    let out = with(ButtonAction::Raw([0x50, 0x06, 0, 0])).unwrap();
    assert_eq!(&out[0..4], &[0x50, 0x06, 0, 0]);
    // A code present elsewhere in the read matrix (here a keyboard-style raw) is allowed too.
    let mut raw2 = raw.clone();
    raw2[60..64].copy_from_slice(&[0x22, 0x03, 0x00, 0x00]);
    let mut v = decode_matrix(&raw2).unwrap();
    v[1] = ButtonAction::Raw([0x22, 0x03, 0, 0]);
    assert!(encode_matrix(&raw2, &v, true).is_ok());
    // Padding positions 16..19 (always zero) do not count as observed codes: an all-zero
    // code can never be written over a real button.
    assert!(matches!(
        with(ButtonAction::Raw([0, 0, 0, 0])),
        Err(HalError::Unsupported(_))
    ));
    let mut raw3 = raw.clone();
    raw3[64..68].copy_from_slice(&[0x22, 0x03, 0x00, 0x00]);
    let mut v = decode_matrix(&raw3).unwrap();
    v[1] = ButtonAction::Raw([0x22, 0x03, 0, 0]);
    assert!(matches!(
        encode_matrix(&raw3, &v, true),
        Err(HalError::Unsupported(_))
    ));
}

#[test]
fn unchanged_dpi_is_not_revalidated_with_bad_y_codes() {
    // XY-independent flag set and an out-of-range Y code: an unchanged table must not
    // block unrelated edits.
    let mut raw = general_raw();
    raw[2] |= 0x80;
    raw[21..23].copy_from_slice(&0xFFFFu16.to_le_bytes());
    let (rate, dpi, light) = decode(&raw);
    let out = encode_general(&raw, rate, &dpi, &light).unwrap();
    assert_diff_within(&raw, &out, &[]);
    // A real DPI edit is still validated.
    let mut d2 = dpi.clone();
    d2.stages[0].x = 1600;
    assert!(matches!(
        encode_general(&raw, rate, &d2, &light),
        Err(HalError::InvalidInput(_))
    ));
}
