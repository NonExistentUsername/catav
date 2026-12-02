//! `Modules/Battery/BatteryFact.swift`.

use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::reactions::reaction_rule::ReactionRule;
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::Stimulus;

/// The Mac's battery level (0 … 1; `None`: no battery) and whether it's on the charger. Sent by
/// the app on a change, only while the feature is on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BatteryChanged {
    pub level: Option<f64>,
    pub charging: bool,
}

impl Stimulus for BatteryChanged {}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Battery {
    pub level: Option<f64>,
    pub charging: bool,
    /// When the charger last went in.
    pub plugged_at: Option<f64>,
}

impl Fact for Battery {
    fn initial() -> Battery {
        Battery::default()
    }
}

impl Battery {
    /// Running low (below 20 %), off the charger.
    pub fn low(&self) -> bool {
        self.level.map(|l| l < 0.20).unwrap_or(false) && !self.charging
    }

    /// Nearly empty (below 10 %), off the charger.
    pub fn nearly_empty(&self) -> bool {
        self.level.map(|l| l < 0.10).unwrap_or(false) && !self.charging
    }
}

/// Keeps `Battery` from `BatteryChanged`.
#[derive(Clone, Copy, Debug)]
pub struct BatteryProjection;

impl BatteryProjection {
    /// The charger going in: a battery that was being read off the charger now charges. The first
    /// reading (the app starting, the feature turned on) is only a baseline.
    pub(crate) fn plugs_in(s: &BatteryChanged, b: &Battery) -> bool {
        s.level.is_some() && s.charging && b.level.is_some() && !b.charging
    }
}

impl Projection for BatteryProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        let Some(s) = stimulus.get::<BatteryChanged>() else {
            return;
        };
        let mut b = facts.fact::<Battery>();
        if Self::plugs_in(s, &b) {
            b.plugged_at = Some(t);
        }
        b.level = s.level;
        b.charging = s.charging;
        facts.set_fact(b);
    }
}

/// The charger goes in: a little perk-up (a Mac with a battery only).
#[derive(Clone, Copy, Debug)]
pub struct PlugInRule;

impl ReactionRule for PlugInRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::perk_up()]
    }

    fn react(&self, stimulus: &dyn Stimulus, facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        let s = stimulus.get::<BatteryChanged>()?;
        if !BatteryProjection::plugs_in(s, &facts.fact::<Battery>()) {
            return None;
        }
        Some(Gesture::perk_up())
    }
}
