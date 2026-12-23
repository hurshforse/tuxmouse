//! Macro editing rules (Qt-free): event labels, appending recorded events,
//! the checks the onboard macro format imposes, deleting macros, and the
//! live key recorder used by the Macros page.

use crate::keys;
use std::collections::HashSet;
use std::time::Instant;
use tuxmouse_core::model::{ButtonAction, DeviceConfig, Macro, MacroEvent};

/// Label and icon name of a macro event ("Press A", "input-keyboard").
pub fn event_label(e: &MacroEvent) -> (String, &'static str) {
    match e {
        MacroEvent::KeyDown(k) => (format!("Press {}", keys::hid_name(*k)), "input-keyboard"),
        MacroEvent::KeyUp(k) => (format!("Release {}", keys::hid_name(*k)), "input-keyboard"),
        MacroEvent::ButtonDown(b) => (
            format!("Press {}", keys::mouse_button_name(*b)),
            "input-mouse",
        ),
        MacroEvent::ButtonUp(b) => (
            format!("Release {}", keys::mouse_button_name(*b)),
            "input-mouse",
        ),
        MacroEvent::Delay(ms) => (format!("Wait {ms} ms"), "chronometer"),
    }
}

/// Longest pause the onboard macro format can hold between two events
/// (12-bit field per docs/re/PROTOCOL_FINDINGS.md). The encoder folds
/// consecutive delays into one field, so this limits their sum too.
pub const MAX_DELAY_MS: u32 = 4095;

/// A recorded pause as one event, capped at [`MAX_DELAY_MS`] (longer idle
/// gaps while recording are shortened, not split: split delays would be
/// summed again by the encoder and rejected).
pub fn recorded_delay(ms: u32) -> MacroEvent {
    MacroEvent::Delay(ms.clamp(1, MAX_DELAY_MS))
}

/// Appends `evs` to a macro's events. A pause next to a trailing pause is
/// merged into it (capped at [`MAX_DELAY_MS`]). Fails (leaving `events`
/// unchanged) when the macro would start with a pause or exceed `max` events.
pub fn append_events(
    events: &mut Vec<MacroEvent>,
    evs: Vec<MacroEvent>,
    max: usize,
) -> Result<(), String> {
    let mut out = events.clone();
    for ev in evs {
        match (out.last_mut(), ev) {
            (Some(MacroEvent::Delay(prev)), MacroEvent::Delay(d)) => {
                *prev = prev.saturating_add(d).min(MAX_DELAY_MS);
            }
            (_, ev) => out.push(ev),
        }
    }
    if matches!(out.first(), Some(MacroEvent::Delay(_))) {
        return Err(
            "A macro cannot start with a pause. Record or insert a key or click first.".into(),
        );
    }
    if out.len() > max {
        return Err("This macro is full".into());
    }
    *events = out;
    Ok(())
}

/// Checks the macro rules the onboard format imposes that core validation
/// does not: no leading pause, no run of pauses above [`MAX_DELAY_MS`], and
/// macros unchanged unless they can be written (`writable`: experimental
/// features on). `device` is the macro list last read from the mouse.
pub fn check_macros(macros: &[Macro], device: &[Macro], writable: bool) -> Result<(), String> {
    if !writable && macros != device {
        return Err(
            "Macro changes can only be written with experimental features enabled. \
                    Enable them in the main menu, or revert the macro edits."
                .into(),
        );
    }
    let mut problems = Vec::new();
    for m in macros {
        if matches!(m.events.first(), Some(MacroEvent::Delay(_))) {
            problems.push(format!(
                "Macro \"{}\" starts with a pause (event 1). Put a key or click before it.",
                m.name
            ));
        }
        let mut run: Option<(usize, u32)> = None;
        for (i, ev) in m.events.iter().chain([&MacroEvent::KeyUp(0)]).enumerate() {
            match (ev, run) {
                (MacroEvent::Delay(d), Some((start, sum))) => {
                    run = Some((start, sum.saturating_add(*d)))
                }
                (MacroEvent::Delay(d), None) => run = Some((i, *d)),
                (_, Some((start, sum))) => {
                    if sum > MAX_DELAY_MS {
                        let what = if i - start > 1 {
                            format!("the pauses at events {}–{i} add up to {sum} ms", start + 1)
                        } else {
                            format!("the pause at event {} is {sum} ms", start + 1)
                        };
                        problems.push(format!(
                            "Macro \"{}\": {what}; at most {MAX_DELAY_MS} ms are allowed between two events.",
                            m.name
                        ));
                    }
                    run = None;
                }
                _ => {}
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

/// Removes macro `idx` and fixes button assignments that refer to macros.
pub fn delete_macro(cfg: &mut DeviceConfig, idx: usize) {
    if idx >= cfg.macros.len() {
        return;
    }
    cfg.macros.remove(idx);
    for b in &mut cfg.buttons {
        if let ButtonAction::Macro { slot, .. } = b {
            let s = usize::from(*slot);
            if s == idx {
                *b = ButtonAction::Disabled;
            } else if s > idx {
                *slot -= 1;
            }
        }
    }
}

/// Live keystroke recorder. Key events come from QML (`Keys.onPressed`/
/// `onReleased`), which carry no timestamp, so pauses are measured here.
#[derive(Debug, Default)]
pub struct Recorder {
    active: bool,
    last: Option<Instant>,
    /// HID usages pressed during this recording (filters autorepeat and the
    /// release of keys pressed before recording started).
    held: HashSet<u8>,
}

impl Recorder {
    pub fn start(&mut self) {
        *self = Recorder {
            active: true,
            ..Default::default()
        };
    }

    pub fn stop(&mut self) {
        *self = Recorder::default();
    }

    pub fn active(&self) -> bool {
        self.active
    }

    /// Events to append for one key transition, or `None` if it is ignored.
    /// `fixed_ms` replaces the measured pause when set; `now` is the time of
    /// the key event (tests pass it explicitly).
    pub fn key_at(
        &mut self,
        hid: u8,
        down: bool,
        fixed_ms: Option<u32>,
        now: Instant,
    ) -> Option<Vec<MacroEvent>> {
        if !self.active {
            return None;
        }
        if down && !self.held.insert(hid) {
            return None; // autorepeat
        }
        if !down && !self.held.remove(&hid) {
            return None; // release of a key pressed before recording
        }
        let mut evs = Vec::new();
        if let Some(last) = self.last {
            let measured = u32::try_from(now.duration_since(last).as_millis()).unwrap_or(u32::MAX);
            evs.push(recorded_delay(fixed_ms.unwrap_or(measured).max(1)));
        }
        self.last = Some(now);
        evs.push(if down {
            MacroEvent::KeyDown(hid)
        } else {
            MacroEvent::KeyUp(hid)
        });
        Some(evs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake;
    use tuxmouse_core::model::MacroRepeat;

    #[test]
    fn deleting_a_macro_fixes_button_slots() {
        let mut cfg = fake::default_config(&fake::M811);
        cfg.macros = vec![
            Macro {
                name: "a".into(),
                events: vec![],
            },
            Macro {
                name: "b".into(),
                events: vec![],
            },
        ];
        cfg.buttons[8] = ButtonAction::Macro {
            slot: 0,
            repeat: MacroRepeat::Times(1),
        };
        cfg.buttons[9] = ButtonAction::Macro {
            slot: 1,
            repeat: MacroRepeat::WhileHeld,
        };
        delete_macro(&mut cfg, 0);
        assert_eq!(cfg.macros.len(), 1);
        assert_eq!(cfg.buttons[8], ButtonAction::Disabled);
        assert_eq!(
            cfg.buttons[9],
            ButtonAction::Macro {
                slot: 0,
                repeat: MacroRepeat::WhileHeld
            }
        );
    }

    #[test]
    fn long_recorded_pauses_are_capped() {
        assert_eq!(recorded_delay(10), MacroEvent::Delay(10));
        assert_eq!(recorded_delay(5000), MacroEvent::Delay(MAX_DELAY_MS));
        assert_eq!(recorded_delay(0), MacroEvent::Delay(1));
    }

    #[test]
    fn appending_merges_pauses_and_refuses_a_leading_pause() {
        let mut ev = Vec::new();
        assert!(append_events(&mut ev, vec![MacroEvent::Delay(50)], 168).is_err());
        assert!(ev.is_empty());
        append_events(
            &mut ev,
            vec![MacroEvent::KeyDown(4), MacroEvent::Delay(4000)],
            168,
        )
        .unwrap();
        append_events(&mut ev, vec![MacroEvent::Delay(50)], 168).unwrap();
        append_events(&mut ev, vec![MacroEvent::Delay(50)], 168).unwrap();
        assert_eq!(
            ev,
            vec![MacroEvent::KeyDown(4), MacroEvent::Delay(MAX_DELAY_MS)]
        );
        assert_eq!(
            append_events(&mut ev, vec![MacroEvent::KeyUp(4)], 2),
            Err("This macro is full".into())
        );
        assert_eq!(ev.len(), 2);
    }

    fn mac(events: Vec<MacroEvent>) -> Macro {
        Macro {
            name: "m".into(),
            events,
        }
    }

    #[test]
    fn check_macros_rejects_what_the_encoder_rejects() {
        use MacroEvent::*;
        let ok = mac(vec![
            KeyDown(4),
            Delay(4000),
            Delay(95),
            KeyUp(4),
            Delay(10),
        ]);
        assert_eq!(check_macros(std::slice::from_ref(&ok), &[], true), Ok(()));

        let lead = mac(vec![Delay(50), KeyDown(4)]);
        assert!(
            check_macros(&[lead], &[], true)
                .unwrap_err()
                .contains("event 1")
        );

        let long = mac(vec![KeyDown(4), Delay(4095), Delay(1), KeyUp(4)]);
        let e = check_macros(&[long], &[], true).unwrap_err();
        assert!(e.contains("events 2–3") && e.contains("4096 ms"), "{e}");
        let tail = mac(vec![KeyDown(4), Delay(5000)]);
        assert!(
            check_macros(&[tail], &[], true)
                .unwrap_err()
                .contains("event 2 is 5000")
        );

        // Without experimental features macros must be left untouched.
        assert!(check_macros(std::slice::from_ref(&ok), &[], false).is_err());
        assert_eq!(
            check_macros(std::slice::from_ref(&ok), std::slice::from_ref(&ok), false),
            Ok(())
        );
        assert_eq!(check_macros(&[], &[], false), Ok(()));
    }

    #[test]
    fn check_macros_survives_huge_imported_delays() {
        use MacroEvent::*;
        let huge = mac(vec![KeyDown(4), Delay(u32::MAX), Delay(1), KeyUp(4)]);
        assert!(
            check_macros(&[huge], &[], true)
                .unwrap_err()
                .contains("events 2–3")
        );
    }

    #[test]
    fn recorder_filters_autorepeat_and_stray_releases() {
        use std::time::Duration;
        let t0 = Instant::now();
        let mut r = Recorder::default();
        assert_eq!(r.key_at(4, true, None, t0), None, "inactive");
        r.start();
        assert_eq!(r.key_at(0x2c, false, None, t0), None, "stray release");
        assert_eq!(
            r.key_at(4, true, None, t0),
            Some(vec![MacroEvent::KeyDown(4)])
        );
        assert_eq!(
            r.key_at(4, true, None, t0 + Duration::from_millis(500)),
            None
        );
        assert_eq!(
            r.key_at(4, false, None, t0 + Duration::from_millis(80)),
            Some(vec![MacroEvent::Delay(80), MacroEvent::KeyUp(4)])
        );
        assert_eq!(
            r.key_at(5, true, Some(20), t0 + Duration::from_secs(9)),
            Some(vec![MacroEvent::Delay(20), MacroEvent::KeyDown(5)])
        );
        assert_eq!(
            r.key_at(5, false, None, t0 + Duration::from_secs(20)),
            Some(vec![MacroEvent::Delay(MAX_DELAY_MS), MacroEvent::KeyUp(5)])
        );
        r.stop();
        assert!(!r.active());
    }

    #[test]
    fn event_labels() {
        assert_eq!(event_label(&MacroEvent::KeyDown(0x04)).0, "Press A");
        assert_eq!(event_label(&MacroEvent::Delay(20)).0, "Wait 20 ms");
    }
}
