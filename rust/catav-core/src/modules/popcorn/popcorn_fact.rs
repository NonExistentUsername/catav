//! `Modules/Popcorn/PopcornFact.swift`.

use super::popcorn_module::PopcornModule;
use super::video_playing_changed::VideoPlayingChanged;
use crate::behavior::activity::Activity;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::module::ModuleID;
use crate::behavior::senses::calendar_fact::CalendarDay;
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::{ActivityStarted, Stimulus};
use crate::math::min;

/// What the cat snacks on during a viewing session.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Snack {
    Popcorn,
    Tea,
}

/// A viewing session and the popcorn bucket's (or tea mug's) state. A session starts with the
/// first video and survives gaps (autoplay, ads, next-episode countdowns) of up to
/// `Popcorn::GAP_ALLOWED`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Popcorn {
    pub session_since: Option<f64>,
    pub video_on: bool,
    pub pieces_left: i64,
    /// Bites this session (the pace slows as it grows).
    pub bites: i64,
    /// Random choices made so far: the next one's draw number (kept across sessions).
    pub draws: u64,
    pub next_snack_at: f64,
    /// Chosen when the session starts and kept until it ends.
    pub snack: Snack,
}

impl Fact for Popcorn {
    fn initial() -> Popcorn {
        Popcorn {
            session_since: None,
            video_on: false,
            pieces_left: Popcorn::CAPACITY,
            bites: 0,
            draws: 0,
            next_snack_at: f64::INFINITY,
            snack: Snack::Popcorn,
        }
    }
}

impl Popcorn {
    pub const CAPACITY: i64 = 15;
    /// How long the screen may go without video before the session ends.
    pub const GAP_ALLOWED: f64 = 20.0;
    /// The watching mood (and the bucket) start this long into a session, so short clips don't
    /// count.
    pub const SETTLE_DELAY: f64 = 3.0;
    /// The first bite comes this long into a session.
    pub const FIRST_BITE_AFTER: f64 = 30.0;

    /// Swift's `Popcorn(draws:)`: no session, the draw counter kept.
    fn keeping_draws(draws: u64) -> Popcorn {
        Popcorn {
            draws,
            ..Popcorn::initial()
        }
    }

    /// The session has lasted long enough to settle in and watch.
    pub fn settled(&self, t: f64) -> bool {
        let Some(since) = self.session_since else {
            return false;
        };
        t - since >= Self::SETTLE_DELAY
    }

    pub fn fill(&self) -> f64 {
        self.pieces_left as f64 / Self::CAPACITY as f64
    }
}

/// Keeps the `Popcorn` fact: starts a session on the first video, ends it after a long gap, and at
/// once for a clip shorter than the settle delay. It keeps running while popcorn is switched off
/// (the switch takes the mood and the bucket away), so switching back on resumes the session.
#[derive(Clone, Debug, Default)]
pub struct PopcornProjection {
    /// When the current gap ends the session; kept here so idle ticks don't read the fact.
    session_ends_at: Option<f64>,
}

impl PopcornProjection {
    pub fn new() -> PopcornProjection {
        PopcornProjection::default()
    }

    /// Counts the cat's own bites and schedules the next one.
    fn snack(&self, activity: &Activity, facts: &mut BrainFacts, t: f64) {
        let mut p = facts.fact::<Popcorn>();
        if p.session_since.is_none() {
            return;
        }
        if *activity == Activity::eat_popcorn() || *activity == Activity::sip_tea() {
            p.pieces_left -= 1;
            p.bites += 1;
            if p.pieces_left == 0 {
                p.next_snack_at = t + activity.duration + 2.0;
            } else {
                let jitter = facts.random(ModuleID::POPCORN, p.draws, 0.0..=1.0);
                p.draws += 1;
                p.next_snack_at = t + activity.duration + Self::interval(p.bites, jitter);
            }
        } else if *activity == Activity::refill_popcorn() || *activity == Activity::refill_tea() {
            p.pieces_left = Popcorn::CAPACITY;
            p.next_snack_at = t + activity.duration + 2.0;
        } else {
            return;
        }
        facts.set_fact(p);
    }

    /// Seconds between bites: 8 s growing by 1.2 s a bite up to 25 s, ±15 %.
    pub(crate) fn interval(bites: i64, jitter: f64) -> f64 {
        min(25.0, 8.0 + 1.2 * bites as f64) * (0.85 + 0.3 * jitter)
    }
}

impl Projection for PopcornProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        if let Some(s) = stimulus.get::<ActivityStarted>() {
            self.snack(&s.activity, facts, t);
            return;
        }
        let Some(s) = stimulus.get::<VideoPlayingChanged>() else {
            return;
        };
        let mut p = facts.fact::<Popcorn>();
        if s.on {
            if p.session_since.is_none() {
                p = Popcorn::keeping_draws(p.draws);
                p.session_since = Some(t);
                p.next_snack_at = t + Popcorn::FIRST_BITE_AFTER;
                let choice = facts.config.modules.get(PopcornModule::SNACK);
                p.snack = if choice == 2.0
                    || (choice == 0.0 && facts.fact::<CalendarDay>().is_winter())
                {
                    Snack::Tea
                } else {
                    Snack::Popcorn
                };
            }
            p.video_on = true;
            self.session_ends_at = None;
        } else if p.video_on {
            if !p.settled(t) {
                // a short clip: no session at all
                p = Popcorn::keeping_draws(p.draws);
                self.session_ends_at = None;
            } else {
                p.video_on = false;
                self.session_ends_at = Some(t + Popcorn::GAP_ALLOWED);
            }
        }
        facts.set_fact(p);
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        let Some(end) = self.session_ends_at else {
            return;
        };
        if t >= end {
            self.session_ends_at = None;
            facts.set_fact(Popcorn::keeping_draws(facts.fact::<Popcorn>().draws));
        }
    }
}
