//! `Behavior/Senses/PointerProjection.swift`.

use super::projection::Projection;
use super::stimulus::{PointerMoved, Stimulus};
use crate::behavior::cat_brain::CatBrain;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::stroke_detector::StrokeDetector;
use crate::math::max;

/// The pointer: its last position, mouse movement as input, and stroking (petting).
#[derive(Clone, Debug, Default)]
pub struct PointerProjection {
    stroke: StrokeDetector,
}

impl PointerProjection {
    pub fn new() -> PointerProjection {
        PointerProjection::default()
    }
}

impl Projection for PointerProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        let Some(moved) = stimulus.get::<PointerMoved>() else {
            return;
        };
        let Some(p) = moved.point else {
            facts.last_pointer = None;
            self.stroke.reset();
            return;
        };
        if let Some(last) = facts.last_pointer
            && last.distance(p) > 1.0
        {
            facts.last_input_at = max(facts.last_input_at, t);
        }
        facts.last_pointer = Some(p);
        if self.stroke.add(p, moved.over_cat, t) {
            facts.petting_until = t + CatBrain::PETTING_LINGER;
            facts.last_stroke_at = t;
            facts.last_input_at = max(facts.last_input_at, t);
        }
    }
}
