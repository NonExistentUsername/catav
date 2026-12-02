//! `Modules/Routines/RoutinesFact.swift`.

use super::routines_module::RoutinesModule;
use crate::behavior::activity::Activity;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::module::ModuleID;
use crate::behavior::module_settings::SettingKey;
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::{ActivityStarted, Stimulus};
use crate::math::{max, min};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// The cat's own routines, each an activity with a cooldown and a weight.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Routine {
    Eat,
    Wash,
    Litter,
    PaperClip,
}

impl Routine {
    /// Every routine, in declaration order (Swift's `allCases`).
    pub const ALL: [Routine; 4] = [
        Routine::Eat,
        Routine::Wash,
        Routine::Litter,
        Routine::PaperClip,
    ];

    pub fn activity(&self) -> Activity {
        match self {
            Routine::Eat => Activity::eat_meal(),
            Routine::Wash => Activity::wash(),
            Routine::Litter => Activity::litter_trip(),
            Routine::PaperClip => Activity::bat_paper_clip(),
        }
    }

    /// At most this often.
    pub fn cooldown(&self) -> f64 {
        match self {
            Routine::Eat => 2.0 * 3600.0,
            Routine::Wash => 30.0 * 60.0,
            Routine::Litter => 3.0 * 3600.0,
            Routine::PaperClip => 6.0 * 3600.0,
        }
    }

    pub(crate) fn weight(&self) -> f64 {
        match self {
            Routine::Eat => 0.5,
            Routine::Wash => 0.7,
            Routine::Litter => 0.35,
            Routine::PaperClip => 0.3,
        }
    }

    pub(crate) fn toggle(&self) -> SettingKey<bool> {
        match self {
            Routine::Eat => RoutinesModule::EATS,
            Routine::Wash => RoutinesModule::WASHES,
            Routine::Litter => RoutinesModule::LITTER,
            Routine::PaperClip => RoutinesModule::PAPER_CLIP,
        }
    }

    pub(crate) fn of(activity: &Activity) -> Option<Routine> {
        Routine::ALL.into_iter().find(|r| r.activity() == *activity)
    }
}

/// The routine due, the one playing (picked or requested), when each last ran, and when the cat
/// picks again.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Routines {
    pub due: Option<Routine>,
    pub playing: Option<Routine>,
    pub playing_since: Option<f64>,
    pub playing_until: Option<f64>,
    /// Looked up by routine only (never iterated).
    pub last: BTreeMap<Routine, f64>,
    /// While awake and away: the earliest next pick.
    pub next_pick_at: Option<f64>,
    /// While asleep: when the cat may wake for a routine.
    pub nap_wake_at: Option<f64>,
    /// Routines in this absence (naps grow likelier with each).
    pub done: i64,
    /// Random choices made so far: the next one's draw number (kept across absences).
    pub draws: u64,
    /// The last input time this absence began after; a newer one is the person back.
    pub absence_of: Option<f64>,
}

impl Fact for Routines {
    fn initial() -> Routines {
        Routines::default()
    }
}

/// Keeps `Routines`:
/// - From 90 s away (and not before the drowsy delay), the awake cat picks a nap (the sleep path
///   as ever; it may pick again in 2–4 minutes if still awake) or a routine whose cooldown is
///   over. After a routine it rests 30–90 s, then picks again, naps likelier each time.
/// - Asleep for 15–30 minutes (twice that at bedtime), it may wake (a wake call) for a routine, or
///   sleep on. Nap Now is never interrupted.
/// - Any input clears the pick at once (the person is back).
///
/// Repeatable: each random choice is the next draw from the cat's seed (`Routines::draws`), never
/// the time. After a jump in time (the Mac woke from sleep) nothing is picked on that tick: the
/// cat just goes to sleep.
#[derive(Clone, Debug, Default)]
pub struct RoutinesProjection {
    last_tick: Option<f64>,
}

impl RoutinesProjection {
    pub fn new() -> RoutinesProjection {
        RoutinesProjection::default()
    }

    fn update(r: &mut Routines, facts: &BrainFacts, t: f64, jumped: bool) {
        let modules = &facts.config.modules;
        let any_on = Routine::ALL.iter().any(|x| modules.get(x.toggle()));
        if !(modules.is_on_id(ModuleID::ROUTINES, true) && any_on) {
            r.due = None;
            r.playing = None;
            r.playing_since = None;
            r.playing_until = None;
            r.next_pick_at = None;
            r.nap_wake_at = None;
            return;
        }
        // The person is back (or this is the first tick). The app's idle reports come from another
        // clock and nudge `last_input_at` by milliseconds: only a move of over a second is a
        // return.
        if r.absence_of
            .map(|a| facts.last_input_at > a + 1.0)
            .unwrap_or(true)
        {
            // A routine they asked for (the request counts as input) keeps playing.
            let requested = r
                .playing_since
                .map(|s| s >= facts.last_input_at)
                .unwrap_or(false);
            let mut fresh = Routines {
                last: r.last.clone(),
                absence_of: Some(facts.last_input_at),
                ..Routines::initial()
            };
            fresh.draws = r.draws;
            if requested {
                fresh.playing = r.playing;
                fresh.playing_since = r.playing_since;
                fresh.playing_until = r.playing_until;
            }
            *r = fresh;
        }
        if let Some(until) = r.playing_until {
            if t >= until {
                r.playing = None;
                r.playing_since = None;
                r.playing_until = None;
                r.due = None;
                r.done += 1;
                r.next_pick_at = Some(t + Self::random(r, facts, 30.0..=90.0));
            }
            return;
        }
        if r.due.is_some() {
            return; // waiting for the routine mood to start it
        }

        if let Some(asleep) = facts.asleep_since {
            r.next_pick_at = None;
            if facts.nap_at.is_some() {
                r.nap_wake_at = None;
                return;
            }
            // Naps run 15–30 minutes, twice that at bedtime; then the cat may wake for a routine,
            // or sleep on (naps weigh more at bedtime and with "Rarely").
            let nap = 900.0..=1800.0;
            let length = if facts.bedtime { 2.0 } else { 1.0 };
            if jumped {
                // the display just woke: not now
                r.nap_wake_at = Some(t + Self::random(r, facts, nap) * length);
                return;
            }
            let wake = match r.nap_wake_at {
                Some(w) => w,
                None => asleep + Self::random(r, facts, nap.clone()) * length,
            };
            r.nap_wake_at = Some(wake);
            if t >= wake {
                if let Some(pick) = Self::pick(r, facts, t, true, 0) {
                    r.due = Some(pick);
                    r.nap_wake_at = None;
                } else {
                    r.nap_wake_at = Some(t + Self::random(r, facts, nap) * length);
                }
            }
            return;
        }
        r.nap_wake_at = None;
        if jumped {
            r.next_pick_at = Some(t + Self::random(r, facts, 120.0..=240.0));
            return;
        }
        let drowsy =
            min(60.0, facts.config.sleep_delay() / 2.0) * (if facts.bedtime { 0.5 } else { 1.0 });
        let due =
            t - facts.last_input_at >= max(90.0, drowsy) && t >= r.next_pick_at.unwrap_or(0.0);
        if !due {
            return;
        }
        let done = r.done;
        if let Some(pick) = Self::pick(r, facts, t, true, done) {
            r.due = Some(pick);
        } else {
            // a nap: sleep comes as ever; look again if still awake
            r.next_pick_at = Some(t + Self::random(r, facts, 120.0..=240.0));
        }
    }

    /// A routine, or `None` for a nap (or when nothing is pickable).
    fn pick(
        r: &mut Routines,
        facts: &BrainFacts,
        t: f64,
        naps: bool,
        done: i64,
    ) -> Option<Routine> {
        let modules = &facts.config.modules;
        let scale =
            [0.5, 1.0, 2.0][(modules.get(RoutinesModule::OFTEN) as i64).clamp(0, 2) as usize];
        let last = facts.fact::<Routines>().last;
        let options: Vec<Routine> = Routine::ALL
            .into_iter()
            .filter(|o| {
                modules.get(o.toggle())
                    && t - last.get(o).copied().unwrap_or(-f64::INFINITY) >= o.cooldown()
            })
            .collect();
        let weights: Vec<f64> = options.iter().map(|o| o.weight() * scale).collect();
        let nap = if naps {
            1.2 * (if facts.bedtime { 6.0 } else { 1.0 }) * 1.5f64.powf(done as f64)
        } else {
            0.0
        };
        let total = weights.iter().fold(0.0, |s, w| s + w) + nap;
        let pickable = total > 0.0 && !options.is_empty();
        if !pickable {
            return None;
        }
        let mut x = Self::random(r, facts, 0.0..=total);
        for (i, o) in options.iter().enumerate() {
            x -= weights[i];
            if x < 0.0 {
                return Some(*o);
            }
        }
        None
    }

    /// The next random choice: from the cat's seed and this module's draw counter, never the time.
    fn random(r: &mut Routines, facts: &BrainFacts, range: RangeInclusive<f64>) -> f64 {
        let v = facts.random(ModuleID::ROUTINES, r.draws, range);
        r.draws += 1;
        v
    }
}

impl Projection for RoutinesProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        let Some(s) = stimulus.get::<ActivityStarted>() else {
            return;
        };
        let Some(routine) = Routine::of(&s.activity) else {
            return;
        };
        let mut r = facts.fact::<Routines>();
        r.playing = Some(routine);
        r.playing_since = Some(t);
        r.playing_until = Some(t + s.activity.duration);
        r.last.insert(routine, t);
        facts.set_fact(r);
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        let before = facts.fact::<Routines>();
        let mut r = before.clone();
        let jumped = self.last_tick.map(|l| t - l > 5.0).unwrap_or(false);
        self.last_tick = Some(t);
        Self::update(&mut r, facts, t, jumped);
        let calling = r.due.is_some();
        if r != before {
            facts.set_fact(r);
        }
        if calling != facts.wake_calls.contains(&ModuleID::ROUTINES) {
            if calling {
                facts.wake_calls.insert(ModuleID::ROUTINES);
            } else {
                facts.wake_calls.remove(&ModuleID::ROUTINES);
            }
        }
    }
}
