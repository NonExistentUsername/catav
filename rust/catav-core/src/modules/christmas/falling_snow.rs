//! `Modules/Christmas/FallingSnow.swift`: the prop's logic (`FallingSnowDrawing` is phase 2).

use super::christmas_fact::Christmas;
use super::christmas_module::ChristmasModule;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const FALLING_SNOW: PropID = PropID::new("fallingSnow");
}

/// Gentle snow falling in the cat's corner while it's Christmas and the snow option is on.
#[derive(Clone, Copy, Debug)]
pub struct FallingSnow;

impl Prop for FallingSnow {
    fn id(&self) -> PropID {
        PropID::FALLING_SNOW
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        if facts.fact::<Christmas>().active_since.is_some()
            && facts.config.modules.get(ChristmasModule::SNOW)
        {
            Some(1.0)
        } else {
            None
        }
    }
}
