//! `Behavior/Senses/SystemProjection.swift`.

use super::projection::Projection;
use super::stimulus::{ActivityReport, BedtimeChanged, SecureInputChanged, Stimulus};
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::math::max;

/// What the system reports: idle times, Secure Input and bedtime.
#[derive(Clone, Copy, Debug)]
pub struct SystemProjection;

impl Projection for SystemProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        if let Some(report) = stimulus.get::<ActivityReport>() {
            facts.last_input_at = max(facts.last_input_at, t - report.since_any_input);
            facts.last_keyboard_at = max(facts.last_keyboard_at, t - report.since_keyboard);
        } else if let Some(secure) = stimulus.get::<SecureInputChanged>() {
            facts.secure_on = secure.on;
        } else if let Some(bedtime) = stimulus.get::<BedtimeChanged>() {
            facts.bedtime = bedtime.on;
        }
    }
}
