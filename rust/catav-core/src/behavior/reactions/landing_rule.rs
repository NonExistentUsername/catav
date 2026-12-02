//! `Behavior/Reactions/LandingRule.swift`.

use super::reaction_rule::ReactionRule;
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::senses::stimulus::{DragEnded, Stimulus};

/// Lands on its feet when put down (only after a real drag).
#[derive(Clone, Copy, Debug)]
pub struct LandingRule;

impl ReactionRule for LandingRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::landing()]
    }

    fn react(&self, stimulus: &dyn Stimulus, facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        if stimulus.get::<DragEnded>().is_some() && facts.dragged {
            Some(Gesture::landing())
        } else {
            None
        }
    }
}
