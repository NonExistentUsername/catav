//! `Modules/Reactions/Shortcuts.swift`.

use super::reactions_module::ReactionsModule;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::{KeyInput, Stimulus};
use crate::input::key_event::{KeyEventKind, ModifierSet};
use crate::keyboard::key_code::KeyCode;

/// What the shortcut reactions remember: the copied chip, the last stamp, a key held down, the last
/// letter typed in Caps Lock. Kept by `ShortcutsProjection`; the rules decide from the same state
/// (as it was before the key), so a rule's gesture and the fact always agree.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Shortcuts {
    /// The last ⌘C or ⌘X (Ctrl on the desktop; refreshed on each); cleared by a ⌘V that pats the
    /// chip down.
    pub copied_at: Option<f64>,
    /// The last pickup the cat played.
    pub picked_up_at: Option<f64>,
    /// The chip in the paw since this pickup (`None`: none held; a paste puts it down).
    pub chip_since: Option<f64>,
    /// The last pat (a chip patted down or a small pat), for its rate.
    pub patted_at: Option<f64>,
    /// The last ⌘V that patted the chip down.
    pub pasted_at: Option<f64>,
    pub stamped_at: Option<f64>,
    /// The key last pressed, and when it started auto-repeating (cleared by its key-up or another
    /// key).
    pub held_key: Option<KeyCode>,
    pub repeating_since: Option<f64>,
    pub leaned_at: Option<f64>,
    /// True for exactly the tick a lean begins.
    pub lean_now: bool,
    pub last_caps_letter_at: Option<f64>,
}

impl Fact for Shortcuts {
    fn initial() -> Shortcuts {
        Shortcuts::default()
    }
}

impl Shortcuts {
    /// How long the cat holds a copied chip.
    pub const HOLD: f64 = 60.0;
    pub(crate) const PICKUP_GAP: f64 = 3.0;
    pub(crate) const PAT_GAP: f64 = 3.0;
    pub(crate) const STAMP_GAP: f64 = 10.0;
    pub(crate) const LEAN_AFTER: f64 = 1.0;
    pub(crate) const LEAN_GAP: f64 = 600.0;
    pub(crate) const BURST_GAP: f64 = 5.0;

    /// A chip is in the paw: picked up, not yet patted down, within a minute of the last copy.
    pub fn holding_chip(&self, t: f64) -> bool {
        let (Some(_), Some(c)) = (self.chip_since, self.copied_at) else {
            return false;
        };
        t - c < Self::HOLD
    }

    /// A copy picks up a chip: none held already, and 3 s since the last pickup.
    pub(crate) fn picks_up(&self, t: f64) -> bool {
        !self.holding_chip(t)
            && self
                .picked_up_at
                .map(|p| t - p >= Self::PICKUP_GAP)
                .unwrap_or(true)
    }

    /// A paste with no chip gives a small pat, at most every 3 s.
    pub(crate) fn pats(&self, t: f64) -> bool {
        self.patted_at
            .map(|p| t - p >= Self::PAT_GAP)
            .unwrap_or(true)
    }

    pub(crate) fn stamps(&self, t: f64) -> bool {
        self.stamped_at
            .map(|s| t - s >= Self::STAMP_GAP)
            .unwrap_or(true)
    }

    pub(crate) fn shouts(&self, t: f64) -> bool {
        self.last_caps_letter_at
            .map(|l| t - l > Self::BURST_GAP)
            .unwrap_or(true)
    }

    pub(crate) const LETTERS: [KeyCode; 26] = [
        KeyCode::A,
        KeyCode::B,
        KeyCode::C,
        KeyCode::D,
        KeyCode::E,
        KeyCode::F,
        KeyCode::G,
        KeyCode::H,
        KeyCode::I,
        KeyCode::J,
        KeyCode::K,
        KeyCode::L,
        KeyCode::M,
        KeyCode::N,
        KeyCode::O,
        KeyCode::P,
        KeyCode::Q,
        KeyCode::R,
        KeyCode::S,
        KeyCode::T,
        KeyCode::U,
        KeyCode::V,
        KeyCode::W,
        KeyCode::X,
        KeyCode::Y,
        KeyCode::Z,
    ];
}

/// A shortcut as the reactions see it: Copy, Paste and Save typed with the config's
/// `shortcut_modifier` (⌘ on the Mac, Ctrl on Windows and Linux).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Shortcut {
    Copy,
    Paste,
    Save,
    CapsLetter,
    Other,
}

impl Shortcut {
    /// `key` with `modifier` as the shortcut modifier. A key that types text is no shortcut:
    /// AltGr+C typing "ć" on Windows comes as Ctrl+Alt+C (on the Mac, ⌘ never types).
    pub(crate) fn new(key: &KeyInput, modifier: ModifierSet) -> Shortcut {
        if key.kind != KeyEventKind::Down || key.is_repeat {
            return Shortcut::Other;
        }
        if !modifier.is_empty() && key.modifiers.contains(modifier) && !key.types_text {
            match key.code {
                KeyCode::C | KeyCode::X => Shortcut::Copy,
                KeyCode::V => Shortcut::Paste,
                KeyCode::S => Shortcut::Save,
                _ => Shortcut::Other,
            }
        } else if key.modifiers.contains(ModifierSet::CAPS_LOCK)
            && Shortcuts::LETTERS.contains(&key.code)
        {
            Shortcut::CapsLetter
        } else {
            Shortcut::Other
        }
    }
}

/// Keeps `Shortcuts`. Each option off, its part stands still.
#[derive(Clone, Copy, Debug)]
pub struct ShortcutsProjection;

impl Projection for ShortcutsProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        let Some(key) = stimulus.get::<KeyInput>() else {
            return;
        };
        let m = &facts.config.modules;
        let mut s = facts.fact::<Shortcuts>();
        match Shortcut::new(key, facts.config.shortcut_modifier) {
            Shortcut::Copy if m.get(ReactionsModule::COPY_PASTE) => {
                if s.picks_up(t) {
                    s.picked_up_at = Some(t);
                    s.chip_since = Some(t);
                }
                s.copied_at = Some(t);
            }
            Shortcut::Paste if m.get(ReactionsModule::COPY_PASTE) => {
                if s.holding_chip(t) {
                    s.pasted_at = Some(t);
                    s.patted_at = Some(t);
                    s.copied_at = None;
                    s.chip_since = None;
                } else if s.pats(t) {
                    s.patted_at = Some(t);
                }
            }
            Shortcut::Save if m.get(ReactionsModule::SAVE) => {
                if s.stamps(t) {
                    s.stamped_at = Some(t);
                }
            }
            Shortcut::CapsLetter if m.get(ReactionsModule::CAPS_LOCK) => {
                s.last_caps_letter_at = Some(t);
            }
            _ => {}
        }
        match key.kind {
            KeyEventKind::Down if !key.is_repeat => {
                s.held_key = Some(key.code);
                s.repeating_since = None;
            }
            KeyEventKind::Down if Some(key.code) == s.held_key && s.repeating_since.is_none() => {
                s.repeating_since = Some(t);
            }
            KeyEventKind::Up if Some(key.code) == s.held_key => {
                s.held_key = None;
                s.repeating_since = None;
            }
            _ => {}
        }
        if s != facts.fact::<Shortcuts>() {
            facts.set_fact(s);
        }
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        let mut s = facts.fact::<Shortcuts>();
        s.lean_now = false;
        if facts.config.modules.get(ReactionsModule::HELD_KEY)
            && let Some(since) = s.repeating_since
            && t - since >= Shortcuts::LEAN_AFTER
            && s.leaned_at
                .map(|l| t - l > Shortcuts::LEAN_GAP)
                .unwrap_or(true)
        {
            s.lean_now = true;
            s.leaned_at = Some(t);
        }
        if s != facts.fact::<Shortcuts>() {
            facts.set_fact(s);
        }
    }
}
