//! `Modules/Christmas/SantaHat.swift`: the prop's logic (`SantaHatDrawing` is phase 2).

use super::christmas_fact::Christmas;
use super::christmas_module::ChristmasModule;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const SANTA_HAT: PropID = PropID::new("santaHat");
}

/// The Santa hat, on the head while it's Christmas and the hat option is on.
#[derive(Clone, Copy, Debug)]
pub struct SantaHat;

impl Prop for SantaHat {
    fn id(&self) -> PropID {
        PropID::SANTA_HAT
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        if facts.fact::<Christmas>().active_since.is_some()
            && facts.config.modules.get(ChristmasModule::HAT)
        {
            Some(1.0)
        } else {
            None
        }
    }
}
