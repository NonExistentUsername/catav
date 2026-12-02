//! `Behavior/Senses/KeyboardProjection.swift`.

use super::projection::Projection;
use super::stimulus::{KeyInput, ModifiersReported, Stimulus};
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::input::key_event::{KeyEventKind, ModifierSet};
use crate::keyboard::key_code::KeyCode;
use crate::math::max;

/// Key presses: the last key and input times, the break session and typing metrics; each tick,
/// the break timer and whether a delete spree began.
#[derive(Clone, Copy, Debug)]
pub struct KeyboardProjection;

impl Projection for KeyboardProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        if let Some(reported) = stimulus.get::<ModifiersReported>() {
            facts.caps_lock = reported.modifiers.contains(ModifierSet::CAPS_LOCK);
        }
        let Some(key) = stimulus.get::<KeyInput>() else {
            return;
        };
        facts.caps_lock = key.modifiers.contains(ModifierSet::CAPS_LOCK);
        match key.kind {
            KeyEventKind::Down => {}
            KeyEventKind::FlagsChanged { is_down } => {
                if !(is_down || key.code == KeyCode::CAPS_LOCK) {
                    return;
                }
            }
            KeyEventKind::Up => return,
        }
        facts.breaks.note_key(t, facts.last_key_at);
        facts.last_key_at = max(facts.last_key_at, t);
        facts.last_input_at = max(facts.last_input_at, t);
        facts.last_keyboard_at = max(facts.last_keyboard_at, t);
        facts.metrics.record(key, t);
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        let limit = facts.config.break_reminder();
        facts.breaks.update(t, facts.last_key_at, limit);
        // With reactions off the spree latch isn't consulted at all.
        facts.delete_spree_began =
            facts.config.reactions_enabled() && facts.metrics.delete_spree(t);
    }
}
