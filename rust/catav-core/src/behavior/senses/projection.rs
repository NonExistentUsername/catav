//! `Behavior/Senses/Projection.swift`.

use super::stimulus::Stimulus;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::strategies::bare_type_name;

/// Keeps some of `BrainFacts` current: `receive` reads stimuli, `tick` does time-only upkeep
/// before each tick's mode is chosen. One per sense, listed in the catalog; both default to
/// nothing. The catalog keeps prototypes; each brain works on its own copies (`clone_box`).
pub trait Projection: Send + Sync {
    fn clone_box(&self) -> Box<dyn Projection>;
    /// Runs after the reaction rules and engines have seen the stimulus against the facts as they
    /// were. Projections run in catalog order, so this one sees what earlier projections wrote for
    /// the same stimulus; a module that needs the value from before the stimulus reads it in a rule.
    fn receive(&mut self, _stimulus: &dyn Stimulus, _facts: &mut BrainFacts, _t: f64) {}
    fn tick(&mut self, _facts: &mut BrainFacts, _t: f64) {}
    /// The projection's type name (Swift's `String(describing: type(of: projection))`).
    fn name(&self) -> &'static str {
        bare_type_name::<Self>()
    }
}

impl Clone for Box<dyn Projection> {
    fn clone(&self) -> Box<dyn Projection> {
        self.clone_box()
    }
}
