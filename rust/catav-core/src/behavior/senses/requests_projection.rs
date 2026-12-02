//! `Behavior/Senses/RequestsProjection.swift`.

use super::projection::Projection;
use super::stimulus::{ActivityRequested, DragBegan, DragEnded, NapRequested, Stimulus};
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::math::max;

/// What the person asks of the cat: a nap, being carried, an activity. Drags and requested
/// activities count as input at the brain's current time; each tick, a nap ends once a key,
/// a keyboard event or a stroke follows it.
#[derive(Clone, Copy, Debug)]
pub struct RequestsProjection;

impl Projection for RequestsProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        if stimulus.get::<NapRequested>().is_some() {
            // Sleep now and stay asleep until a key press or a stroke — mouse movement doesn't wake
            // a cat that was asked to nap (the click that asked would otherwise wake it at once).
            facts.nap_at = Some(max(t, facts.now));
            facts.activity.activity_until = -f64::INFINITY;
        } else if stimulus.get::<DragBegan>().is_some() {
            facts.dragged = true;
            facts.last_input_at = max(facts.last_input_at, facts.now);
        } else if stimulus.get::<DragEnded>().is_some() {
            if !facts.dragged {
                return;
            }
            facts.dragged = false;
            facts.last_input_at = max(facts.last_input_at, facts.now);
        } else if let Some(request) = stimulus.get::<ActivityRequested>()
            && request.activity.wakes
        {
            facts.last_input_at = max(facts.last_input_at, facts.now);
        }
    }

    fn tick(&mut self, facts: &mut BrainFacts, _t: f64) {
        if let Some(nap) = facts.nap_at
            && (facts.last_key_at > nap
                || facts.last_stroke_at > nap
                || facts.last_keyboard_at > nap)
        {
            facts.nap_at = None;
        }
    }
}
