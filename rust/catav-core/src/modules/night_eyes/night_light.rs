//! `Modules/NightEyes/NightLight.swift`: the prop's logic (`NightLightDrawing`, which dims the
//! scene by `NightEyesModule::DIM`, is phase 2).

use super::night_fact::Night;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const NIGHT_LIGHT: PropID = PropID::new("nightLight");
}

/// Night as a prop: no layers of its own; it dims the scene by the night's amount.
#[derive(Clone, Copy, Debug)]
pub struct NightLight;

impl Prop for NightLight {
    fn id(&self) -> PropID {
        PropID::NIGHT_LIGHT
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        let a = facts.fact::<Night>().amount;
        if a > 0.0 { Some(a) } else { None }
    }
}
