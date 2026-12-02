//! `Modules/Christmas/ChristmasFact.swift`.

use super::christmas_module::ChristmasModule;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::senses::projection::Projection;

/// When Christmas (by the person's choice) became active; `None` while it isn't.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Christmas {
    pub active_since: Option<f64>,
}

impl Fact for Christmas {
    fn initial() -> Christmas {
        Christmas::default()
    }
}

/// Keeps `Christmas` from the calendar and the person's choice.
#[derive(Clone, Copy, Debug)]
pub struct ChristmasProjection;

impl Projection for ChristmasProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        let active = ChristmasModule::is_active(facts);
        let since = facts.fact::<Christmas>().active_since;
        if active && since.is_none() {
            facts.set_fact(Christmas {
                active_since: Some(t),
            });
        }
        if !active && since.is_some() {
            facts.set_fact(Christmas { active_since: None });
        }
    }
}
