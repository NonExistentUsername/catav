//! `Modules/Dozing/DozeFact.swift`.

use super::dozing_module::DozingModule;
use crate::behavior::cat_brain::CatBrain;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::module::ModuleID;
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::{KeyInput, Stimulus};
use crate::input::key_event::KeyEventKind;
use std::ops::RangeInclusive;

/// The typing stretch and the doze cycle: dozing until, then alert until.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Doze {
    pub stretch_start: Option<f64>,
    pub last_key: f64,
    pub dozing_until: Option<f64>,
    pub alert_until: f64,
    /// Dozes so far in this stretch (varies each one's length).
    pub dozes: i64,
    /// Random choices made so far: the next one's draw number (kept across stretches).
    pub draws: u64,
}

impl Fact for Doze {
    fn initial() -> Doze {
        Doze {
            stretch_start: None,
            last_key: -f64::INFINITY,
            dozing_until: None,
            alert_until: -f64::INFINITY,
            dozes: 0,
            draws: 0,
        }
    }
}

impl Doze {
    /// Ends a doze, however it ends (the cycle, a pause, a password field, Nap Now): the cat stays
    /// alert for 1–3 minutes. Nothing if it isn't dozing.
    pub fn wake(&mut self, t: f64, seed: u64) {
        if self.dozing_until.is_none() {
            return;
        }
        self.dozing_until = None;
        self.alert_until = t + DozeProjection::random(self, seed, 60.0..=180.0);
        self.dozes += 1;
    }
}

/// Keeps `Doze`: a stretch runs while keys come less than 2 minutes apart. Once it's long enough
/// (half at bedtime) the cat dozes for 20–40 s, then stays alert 1–3 minutes, and so on. A doze
/// ends at once when the keys stop for 2 s (it's caught napping) or the feature is switched off.
#[derive(Clone, Copy, Debug, Default)]
pub struct DozeProjection;

impl DozeProjection {
    pub const GAP: f64 = 120.0;

    /// The next random choice: from the cat's seed and the doze's draw counter, never the time.
    pub(crate) fn random(d: &mut Doze, seed: u64, range: RangeInclusive<f64>) -> f64 {
        let v = BrainFacts::random_with_seed(seed, ModuleID::DOZING, d.draws, range);
        d.draws += 1;
        v
    }
}

impl Projection for DozeProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        let Some(k) = stimulus.get::<KeyInput>() else {
            return;
        };
        if k.kind != KeyEventKind::Down || k.is_repeat {
            return;
        }
        let mut d = facts.fact::<Doze>();
        if d.stretch_start.is_none() || t - d.last_key >= Self::GAP {
            d = Doze {
                stretch_start: Some(t),
                draws: d.draws,
                ..Doze::initial()
            };
        }
        d.last_key = t;
        facts.set_fact(d);
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        let mut d = facts.fact::<Doze>();
        let before = d;
        let on = facts.config.modules.is_on_id(ModuleID::DOZING, true);
        let after =
            facts.config.modules.get(DozingModule::AFTER) * (if facts.bedtime { 0.5 } else { 1.0 });
        if !on
            || d.stretch_start.map(|s| t - s < after).unwrap_or(true)
            || t - d.last_key >= Self::GAP
        {
            d.dozing_until = None;
        } else if let Some(until) = d.dozing_until {
            // The cycle's end, or the keys pausing (held keys count: their repeats keep
            // `last_key_at` fresh).
            if t >= until || t - facts.last_key_at >= CatBrain::TYPING_WINDOW {
                d.wake(t, facts.seed);
            }
        } else if t >= d.alert_until && t - facts.last_key_at < CatBrain::TYPING_WINDOW {
            d.dozing_until = Some(t + Self::random(&mut d, facts.seed, 20.0..=40.0));
        }
        if d != before {
            facts.set_fact(d);
        }
    }
}
