//! `Modules/BreakReminders/BreakConditions.swift`.

use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::strategies::Condition;

/// The break reminder is due or showing (its timers advance in `KeyboardProjection::tick`).
#[derive(Clone, Copy, Debug)]
pub struct BreakDue;

impl Condition for BreakDue {
    fn holds(&self, f: &BrainFacts, _t: f64) -> bool {
        f.breaks.nudge_start.is_some()
    }
}
