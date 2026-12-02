//! `Modules/NewYear/NewYearFact.swift`.

use super::fireworks_schedule::{Burst, FireworksSchedule};
use super::new_year_clock::NewYearClock;
use super::new_years_eve_mode::MidnightNear;
use crate::behavior::activity::Activity;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::module::ModuleID;
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::{ActivityStarted, Stimulus};

/// New Year's Eve as the brain knows it: the burst that went off this tick, if any, and the
/// sparkler (held until, and the evening it was held).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct NewYearFact {
    pub burst_now: Option<Burst>,
    pub sparkler_until: f64,
    pub sparkler_evening: Option<u64>,
}

impl Fact for NewYearFact {
    fn initial() -> NewYearFact {
        NewYearFact {
            burst_now: None,
            sparkler_until: -f64::INFINITY,
            sparkler_evening: None,
        }
    }
}

/// Follows the evening's fireworks schedule so the cat can glance up at each burst; calls a
/// sleeping cat up for midnight (−30 s … +60 s); notes the sparkler.
#[derive(Clone, Debug, Default)]
pub struct NewYearProjection {
    seed: Option<u64>,
    night: Vec<Burst>,
    next: usize,
    last: Option<f64>,
}

impl NewYearProjection {
    pub fn new() -> NewYearProjection {
        NewYearProjection::default()
    }
}

impl Projection for NewYearProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        let Some(s) = stimulus.get::<ActivityStarted>() else {
            return;
        };
        if s.activity != Activity::hold_sparkler() {
            return;
        }
        let mut f = facts.fact::<NewYearFact>();
        f.sparkler_until = t + s.activity.duration;
        f.sparkler_evening = NewYearClock::evening(facts, t).map(|(_, seed)| seed);
        facts.set_fact(f);
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        let mut burst: Option<Burst> = None;
        if let Some((seconds, seed)) = NewYearClock::evening(facts, t) {
            if self.seed != Some(seed) {
                self.seed = Some(seed);
                self.night = FireworksSchedule::night(seed);
                self.last = None;
            }
            if let Some(l) = self.last
                && seconds >= l
                && seconds - l < 1.0
            {
                while self.next < self.night.len() && self.night[self.next].time <= seconds {
                    burst = Some(self.night[self.next]);
                    self.next += 1;
                }
            } else {
                self.next = FireworksSchedule::first_after(seconds, &self.night);
            }
            self.last = Some(seconds);
        } else {
            self.last = None;
        }
        if facts.fact::<NewYearFact>().burst_now != burst {
            let mut f = facts.fact::<NewYearFact>();
            f.burst_now = burst;
            facts.set_fact(f);
        }
        let midnight = self
            .last
            .map(|l| MidnightNear::WINDOW.contains(&l))
            .unwrap_or(false);
        if midnight != facts.wake_calls.contains(&ModuleID::NEW_YEAR) {
            if midnight {
                facts.wake_calls.insert(ModuleID::NEW_YEAR);
            } else {
                facts.wake_calls.remove(&ModuleID::NEW_YEAR);
            }
        }
    }
}
