//! `Modules/Petting/PettingConditions.swift`.

use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::strategies::Condition;

/// A stroke over the cat lingers.
#[derive(Clone, Copy, Debug)]
pub struct StrokeLingers;

impl Condition for StrokeLingers {
    fn holds(&self, f: &BrainFacts, t: f64) -> bool {
        t < f.petting_until
    }
}
