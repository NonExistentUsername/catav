//! `Modules/Reactions/EnterTapRule.swift`.

use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::reactions::reaction_rule::ReactionRule;
use crate::behavior::senses::stimulus::{KeyInput, Stimulus};
use crate::input::key_event::KeyEventKind;
use crate::keyboard::key_code::KeyCode;

/// A nod at Return (or keypad Enter). Silent while Reactions is off (the brain skips an off
/// module's rules).
#[derive(Clone, Copy, Debug)]
pub struct EnterTapRule;

impl ReactionRule for EnterTapRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::enter_tap()]
    }

    fn react(&self, stimulus: &dyn Stimulus, _facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        let key = stimulus.get::<KeyInput>()?;
        if key.kind != KeyEventKind::Down
            || key.is_repeat
            || !(key.code == KeyCode::RETURN || key.code == KeyCode::KEYPAD_ENTER)
        {
            return None;
        }
        Some(Gesture::enter_tap())
    }
}
