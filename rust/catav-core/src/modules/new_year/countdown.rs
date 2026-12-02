//! `Modules/NewYear/Countdown.swift`: the prop's logic (`CountdownDrawing`, which lights the
//! second's digit on the number row in `Countdown.color`, is phase 2).

use super::new_year_clock::NewYearClock;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const COUNTDOWN: PropID = PropID::new("countdown");
}

/// The last ten seconds of the year on the number row: 23:59:50 lights 0, then 9, 8 … 1 at
/// 23:59:59, one key per second in white-gold. Scenery: it plays whatever the cat is doing. Its
/// fill is the seconds from midnight (−10 … 0).
#[derive(Clone, Copy, Debug)]
pub struct Countdown;

impl Prop for Countdown {
    fn id(&self) -> PropID {
        PropID::COUNTDOWN
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        let s = NewYearClock::seconds_from_midnight(facts, t)?;
        if (-10.0..0.0).contains(&s) {
            Some(s)
        } else {
            None
        }
    }
}
