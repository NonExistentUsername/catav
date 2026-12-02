//! `Behavior/Reactions/ReactionRule.swift`.

use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::strategies::bare_type_name;
use crate::behavior::senses::stimulus::Stimulus;

/// A one-off reaction: which gesture, if any, for this stimulus, and which for this tick. Listed in
/// the catalog, in the order the brain asks them; both default to none. A rule only reads the facts;
/// anything it needs remembered is kept by a projection.
pub trait ReactionRule: Send + Sync {
    /// Every gesture the rule can play, so the catalog can check their clips.
    fn gestures(&self) -> Vec<Gesture>;
    /// Sees the facts as they were before the stimulus. Its gesture plays on the next tick, in arrival order.
    fn react(&self, _stimulus: &dyn Stimulus, _facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        None
    }
    /// Runs each tick after the mode, its activities and "in the zone"; its gesture plays last.
    fn tick(&self, _facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        None
    }
    /// The rule's type name, as decision traces and catalog problems name it
    /// (Swift's `String(describing: type(of: rule))`).
    fn name(&self) -> &'static str {
        bare_type_name::<Self>()
    }
}
