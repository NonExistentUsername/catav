//! `Modules/NewYear/Garland.swift`: the prop's logic (`GarlandDrawing`, its route around the
//! keyboard and its bulbs, is phase 2).

use super::new_year_module::NewYearModule;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const GARLAND: PropID = PropID::new("garland");
}

/// A string of lights around the keyboard while New Year's decorations are up and Garlands is on.
/// Its variant is `colors × 10 + lightMode`.
#[derive(Clone, Copy, Debug)]
pub struct Garland;

impl Prop for Garland {
    fn id(&self) -> PropID {
        PropID::GARLAND
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        if NewYearModule::decorated(facts) && facts.config.modules.get(NewYearModule::GARLANDS) {
            Some(1.0)
        } else {
            None
        }
    }

    fn variant(&self, facts: &BrainFacts, _t: f64) -> i64 {
        let m = &facts.config.modules;
        (m.get(NewYearModule::COLORS) as i64) * 10 + (m.get(NewYearModule::LIGHT_MODE) as i64)
    }
}
