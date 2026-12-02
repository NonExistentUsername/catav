//! `Modules/Sleep/SleepConditions.swift`.

use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::strategies::Condition;
use crate::math::min;

/// Asleep is due: Nap Now is in force, or no input for the sleep delay (halved at bedtime).
/// (An expired nap request is cleared by `RequestsProjection::tick`.)
#[derive(Clone, Copy, Debug)]
pub struct SleepDue;

impl Condition for SleepDue {
    fn holds(&self, f: &BrainFacts, t: f64) -> bool {
        f.nap_at.is_some()
            || t - f.last_input_at >= f.config.sleep_delay() * (if f.bedtime { 0.5 } else { 1.0 })
    }
}

/// A sleeping cat stays asleep: Nap Now is in force, or sleep is due and no module calls it up
/// (`BrainFacts::wake_calls`).
#[derive(Clone, Copy, Debug)]
pub struct StaysAsleep;

impl Condition for StaysAsleep {
    fn holds(&self, f: &BrainFacts, t: f64) -> bool {
        f.nap_at.is_some() || (f.wake_calls.is_empty() && SleepDue.holds(f, t))
    }
}

/// Nap Now is in force (an expired request is cleared by `RequestsProjection::tick`).
#[derive(Clone, Copy, Debug)]
pub struct NapInForce;

impl Condition for NapInForce {
    fn holds(&self, f: &BrainFacts, _t: f64) -> bool {
        f.nap_at.is_some()
    }
}

/// No input for the drowsy delay: half the sleep delay, at most a minute (halved at bedtime).
#[derive(Clone, Copy, Debug)]
pub struct IdleBeyondDrowsyDelay;

impl Condition for IdleBeyondDrowsyDelay {
    fn holds(&self, f: &BrainFacts, t: f64) -> bool {
        t - f.last_input_at
            >= min(60.0, f.config.sleep_delay() / 2.0) * (if f.bedtime { 0.5 } else { 1.0 })
    }
}
