//! `Modules/Christmas/SettledSnow.swift`: the prop's logic (`SettledSnowDrawing` is phase 2).

use super::christmas_fact::Christmas;
use super::christmas_module::ChristmasModule;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const SETTLED_SNOW: PropID = PropID::new("settledSnow");
}

/// Snow settling on the keyboard edge and the ear tips. Its fill is the ear caps' amount: it
/// builds over `EAR_CYCLE` seconds, then the caps reset (the cat shakes them off when resting).
#[derive(Clone, Copy, Debug)]
pub struct SettledSnow;

impl SettledSnow {
    pub const EAR_CYCLE: f64 = 600.0;
}

impl Prop for SettledSnow {
    fn id(&self) -> PropID {
        PropID::SETTLED_SNOW
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        let since = facts.fact::<Christmas>().active_since?;
        if !facts.config.modules.get(ChristmasModule::SNOW) {
            return None;
        }
        Some((t - since) % Self::EAR_CYCLE / Self::EAR_CYCLE)
    }
}
