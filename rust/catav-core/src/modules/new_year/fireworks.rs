//! `Modules/NewYear/Fireworks.swift`: the prop's logic (`FireworksDrawing` is phase 2).

use super::new_year_clock::NewYearClock;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const FIREWORKS: PropID = PropID::new("fireworks");
}

/// Fireworks in the sky beside and above the cat through the fireworks evening (Dec 31 from 18:00
/// to 00:30; every evening with "Always"). Its fill is the seconds since 18:00 (seconds from
/// midnight + 21600), its variant the evening's seed: the drawing plays the same schedule the
/// brain follows, so the cat glances up at the very bursts it shows.
#[derive(Clone, Copy, Debug)]
pub struct Fireworks;

impl Prop for Fireworks {
    fn id(&self) -> PropID {
        PropID::FIREWORKS
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        NewYearClock::evening(facts, t).map(|(seconds, _)| seconds - NewYearClock::EVENING_START)
    }

    fn variant(&self, facts: &BrainFacts, t: f64) -> i64 {
        NewYearClock::evening(facts, t)
            .map(|(_, seed)| seed as i64)
            .unwrap_or(0)
    }
}
