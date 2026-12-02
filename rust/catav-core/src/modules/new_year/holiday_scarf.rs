//! `Modules/NewYear/HolidayScarf.swift`: the prop's logic (`HolidayScarfDrawing` is phase 2).

use super::new_year_module::NewYearModule;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const HOLIDAY_SCARF: PropID = PropID::new("holidayScarf");
}

/// A knitted holiday scarf while New Year's decorations are up and Holiday scarf is on. Worn at
/// the neck, it stands in for the theme's scarf or bow tie.
#[derive(Clone, Copy, Debug)]
pub struct HolidayScarf;

impl Prop for HolidayScarf {
    fn id(&self) -> PropID {
        PropID::HOLIDAY_SCARF
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        if NewYearModule::decorated(facts) && facts.config.modules.get(NewYearModule::SCARF) {
            Some(1.0)
        } else {
            None
        }
    }
}
