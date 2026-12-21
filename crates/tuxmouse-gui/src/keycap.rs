//! Key-combination capture (Qt-free state machine). QML forwards
//! `Keys.onPressed`/`onReleased` with the event's `nativeScanCode` (XKB
//! keycode = evdev + 8), which is mapped to HID usages, so the keyboard
//! layout does not matter.
//!
//! Rules (same as the GTK version): autorepeat presses of a held key are
//! ignored; the combination is finished when every key pressed during the
//! capture is released and at least one non-modifier key was captured;
//! releases of keys pressed before the capture started are ignored; a
//! modifier pressed and released on its own is dropped; Esc cancels only
//! while no key is held (otherwise it is recorded as a key).

use crate::keys;
use std::collections::HashSet;
use tuxmouse_core::model::Modifiers;

/// HID usage of Escape.
pub const ESC: u8 = 0x29;

#[derive(Debug, Default)]
pub struct Capture {
    mods: u8,
    keys: Vec<u8>,
    /// HID usages currently held down (pressed during this capture).
    held: HashSet<u8>,
    max_keys: usize,
    allow_mods: bool,
    active: bool,
}

/// Result of feeding one key event to a [`Capture`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Not capturing, or the key is unknown/ignored.
    Ignored,
    /// Still capturing; the current partial combination changed.
    Progress,
    /// Esc with nothing held: capture cancelled.
    Cancelled,
    /// Combination complete.
    Done(Modifiers, [u8; 2]),
}

impl Capture {
    /// Starts a capture of up to `max_keys` (1 or 2) non-modifier keys;
    /// `allow_mods = false` ignores modifiers (single key capture).
    pub fn start(&mut self, max_keys: usize, allow_mods: bool) {
        *self = Capture {
            max_keys: max_keys.clamp(1, 2),
            allow_mods,
            active: true,
            ..Default::default()
        };
    }

    pub fn cancel(&mut self) {
        *self = Capture::default();
    }

    pub fn active(&self) -> bool {
        self.active
    }

    /// No key of this capture is held (Esc then cancels).
    pub fn idle(&self) -> bool {
        self.held.is_empty()
    }

    /// The partial combination captured so far.
    pub fn current(&self) -> (Modifiers, [u8; 2]) {
        (Modifiers(self.mods), self.combo())
    }

    /// A key went down. `autorepeat` events never change the capture.
    pub fn press_scancode(&mut self, scancode: u32, autorepeat: bool) -> Step {
        if !self.active {
            return Step::Ignored;
        }
        let Some(hid) = keys::hid_from_scancode(scancode) else {
            return Step::Ignored;
        };
        if hid == ESC && self.idle() {
            self.cancel();
            return Step::Cancelled;
        }
        if autorepeat {
            return Step::Ignored;
        }
        self.press(hid);
        Step::Progress
    }

    /// A key went up. Autorepeat releases (X11 sends release/press pairs
    /// while a key is held) are ignored.
    pub fn release_scancode(&mut self, scancode: u32, autorepeat: bool) -> Step {
        if !self.active || autorepeat {
            return Step::Ignored;
        }
        let Some(hid) = keys::hid_from_scancode(scancode) else {
            return Step::Ignored;
        };
        match self.release(hid) {
            Some((m, k)) => {
                self.cancel();
                Step::Done(m, k)
            }
            None => Step::Progress,
        }
    }

    fn press(&mut self, hid: u8) {
        if !self.held.insert(hid) {
            return;
        }
        if keys::is_modifier(hid) {
            if self.allow_mods {
                self.mods |= keys::modifier_bit(hid);
            }
        } else if !self.keys.contains(&hid) && self.keys.len() < self.max_keys {
            self.keys.push(hid);
        }
    }

    fn release(&mut self, hid: u8) -> Option<(Modifiers, [u8; 2])> {
        if !self.held.remove(&hid) {
            return None;
        }
        if self.keys.is_empty() && keys::is_modifier(hid) {
            // Modifier pressed and let go on its own: not part of the combo.
            self.mods &= !keys::modifier_bit(hid);
        }
        if self.held.is_empty() && !self.keys.is_empty() {
            return Some((Modifiers(self.mods), self.combo()));
        }
        None
    }

    fn combo(&self) -> [u8; 2] {
        [
            self.keys.first().copied().unwrap_or(0),
            self.keys.get(1).copied().unwrap_or(0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CTRL: u8 = 0xe0;
    const B: u8 = 0x05;

    fn sc(hid: u8) -> u32 {
        u32::from(tuxmouse_core::keys::hid_to_evdev(hid).unwrap()) + 8
    }

    fn cap(max: usize) -> Capture {
        let mut c = Capture::default();
        c.start(max, true);
        c
    }

    #[test]
    fn autorepeat_does_not_block_completion() {
        let mut c = cap(1);
        c.press(CTRL);
        for _ in 0..20 {
            c.press(B); // held past the autorepeat delay
        }
        assert_eq!(c.release(B), None);
        assert_eq!(c.release(CTRL), Some((Modifiers(1), [B, 0])));
        assert!(c.idle());
    }

    #[test]
    fn stray_release_is_ignored() {
        let mut c = cap(1);
        // Release of the key that toggled recording (pressed before it).
        assert_eq!(c.release(0x2c), None);
        c.press(B);
        assert_eq!(c.release(0x2c), None);
        assert_eq!(c.release(B), Some((Modifiers(0), [B, 0])));
    }

    #[test]
    fn modifier_released_alone_is_dropped() {
        let mut c = cap(1);
        c.press(CTRL);
        assert_eq!(c.release(CTRL), None);
        c.press(B);
        assert_eq!(c.release(B), Some((Modifiers(0), [B, 0])));
    }

    #[test]
    fn esc_cancels_again_after_a_long_hold() {
        let mut c = cap(1);
        c.press(B);
        c.press(B);
        c.press(B);
        assert!(!c.idle());
        assert!(c.release(B).is_some());
        assert!(c.idle(), "Esc would cancel now");
        // Esc while a key is held is recorded as a key (second key slot).
        let mut c = cap(2);
        c.press(B);
        c.press(ESC);
        assert_eq!(c.release(ESC), None);
        assert_eq!(c.release(B), Some((Modifiers(0), [B, ESC])));
    }

    #[test]
    fn scancode_events_follow_the_qt_rules() {
        let mut c = Capture::default();
        assert_eq!(c.press_scancode(sc(B), false), Step::Ignored, "inactive");
        c.start(2, true);
        assert_eq!(c.press_scancode(sc(CTRL), false), Step::Progress);
        assert_eq!(c.press_scancode(sc(B), false), Step::Progress);
        // X11 autorepeat: synthetic release + press pairs.
        for _ in 0..5 {
            assert_eq!(c.release_scancode(sc(B), true), Step::Ignored);
            assert_eq!(c.press_scancode(sc(B), true), Step::Ignored);
        }
        assert_eq!(c.current(), (Modifiers(1), [B, 0]));
        assert_eq!(c.release_scancode(sc(B), false), Step::Progress);
        assert_eq!(
            c.release_scancode(sc(CTRL), false),
            Step::Done(Modifiers(1), [B, 0])
        );
        assert!(!c.active());

        // Esc cancels while idle, also as an autorepeat press.
        c.start(1, true);
        assert_eq!(c.press_scancode(sc(ESC), true), Step::Cancelled);
        assert!(!c.active());

        // Single-key capture ignores modifiers; unknown scan codes are ignored.
        c.start(1, false);
        assert_eq!(c.press_scancode(0, false), Step::Ignored);
        c.press_scancode(sc(CTRL), false);
        c.press_scancode(sc(B), false);
        c.release_scancode(sc(CTRL), false);
        assert_eq!(
            c.release_scancode(sc(B), false),
            Step::Done(Modifiers(0), [B, 0])
        );
    }
}
