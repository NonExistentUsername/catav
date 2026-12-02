//! `Modules/Headphones/HeadphonesProp.swift`: the prop's logic (`HeadphonesDrawing` is phase 2).

use super::headphones_fact::HeadphonesWorn;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const HEADPHONES: PropID = PropID::new("headphones");
}

/// The theme's headphones on the cat's head while the person wears theirs.
#[derive(Clone, Copy, Debug)]
pub struct HeadphonesProp;

impl Prop for HeadphonesProp {
    fn id(&self) -> PropID {
        PropID::HEADPHONES
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        if facts.fact::<HeadphonesWorn>().on {
            Some(1.0)
        } else {
            None
        }
    }
}
