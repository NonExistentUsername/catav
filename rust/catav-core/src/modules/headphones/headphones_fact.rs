//! `Modules/Headphones/HeadphonesFact.swift`.

use super::headphones_changed::HeadphonesChanged;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::Stimulus;

/// Whether the person is wearing headphones (the Mac's sound goes to them).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct HeadphonesWorn {
    pub on: bool,
}

impl Fact for HeadphonesWorn {
    fn initial() -> HeadphonesWorn {
        HeadphonesWorn::default()
    }
}

/// Keeps `HeadphonesWorn` from `HeadphonesChanged`.
#[derive(Clone, Copy, Debug, Default)]
pub struct HeadphonesProjection;

impl Projection for HeadphonesProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, _t: f64) {
        if let Some(s) = stimulus.get::<HeadphonesChanged>() {
            let mut worn = facts.fact::<HeadphonesWorn>();
            worn.on = s.on;
            facts.set_fact(worn);
        }
    }
}
