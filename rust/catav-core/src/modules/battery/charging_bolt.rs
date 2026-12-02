//! `Modules/Battery/ChargingBolt.swift`: the prop's logic (`ChargingBoltDrawing` is phase 2).

use super::battery_fact::Battery;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const CHARGING_BOLT: PropID = PropID::new("chargingBolt");
}

/// A small yellow lightning bolt beside the cat for 2 s after the charger goes in; its fill is the
/// time since (0 … 1).
#[derive(Clone, Copy, Debug)]
pub struct ChargingBolt;

impl ChargingBolt {
    pub const LENGTH: f64 = 2.0;
}

impl Prop for ChargingBolt {
    fn id(&self) -> PropID {
        PropID::CHARGING_BOLT
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        let b = facts.fact::<Battery>();
        let p = b.plugged_at?;
        if t - p < Self::LENGTH && b.charging {
            Some((t - p) / Self::LENGTH)
        } else {
            None
        }
    }
}
