//! `Modules/Reactions/DeleteSpreeRule.swift`.

use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::reactions::reaction_rule::ReactionRule;

/// Ears flat once per delete spree, when reactions are on (the keyboard projection notices the
/// spree).
#[derive(Clone, Copy, Debug)]
pub struct DeleteSpreeRule;

impl ReactionRule for DeleteSpreeRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::ears_flat()]
    }

    fn tick(&self, facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        facts.delete_spree_began.then(Gesture::ears_flat)
    }
}
