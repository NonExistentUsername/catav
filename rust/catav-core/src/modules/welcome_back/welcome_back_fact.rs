//! `Modules/WelcomeBack/WelcomeBackFact.swift`.

use super::welcome_back_module::WelcomeBackModule;
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::module::ModuleID;
use crate::behavior::reactions::reaction_rule::ReactionRule;
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::Stimulus;
use crate::math::max;

/// The Mac woke from sleep after `duration` seconds (wall clock). The brain's clock stops while the
/// Mac sleeps, so the app says how long it was.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MacSlept {
    pub duration: f64,
}

impl Stimulus for MacSlept {}

/// When the person last came back after the chosen absence, and whether that's been greeted.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct WelcomeBack {
    /// The last input time seen (`None` before the first).
    pub seen_input_at: Option<f64>,
    /// Time the Mac slept since that input (the brain's clock stops while it sleeps).
    pub slept: f64,
    /// The input that ended the last long absence.
    pub returned_at: Option<f64>,
    /// A return noticed as its input arrived, for the next tick.
    pub pending: bool,
    /// True for exactly the tick after a return is noticed.
    pub returned_now: bool,
    /// The return already greeted (by the wake from sleep, or the rule).
    pub greeted_at: Option<f64>,
}

impl Fact for WelcomeBack {
    fn initial() -> WelcomeBack {
        WelcomeBack::default()
    }
}

impl WelcomeBack {
    /// A return to greet as a sleeping cat wakes: one at or after it fell asleep, not yet greeted.
    pub(crate) fn greets_on_waking(&self, asleep_since: f64) -> Option<f64> {
        let r = self.returned_at?;
        // Swift's guard as written (`r >= asleepSince`), so a NaN declines here as it does there.
        if r >= asleep_since && self.greeted_at != Some(r) {
            Some(r)
        } else {
            None
        }
    }
}

/// Notices a return as its input arrives (so it also works while the cat is hidden and not
/// ticking): the last input moved forward (by more than a second: the app's idle reports nudge it
/// by milliseconds) after at least the chosen absence, counting the time the Mac slept.
#[derive(Clone, Copy, Debug, Default)]
pub struct WelcomeBackProjection;

impl WelcomeBackProjection {
    fn note(w: &mut WelcomeBack, facts: &BrainFacts) {
        let input = facts.last_input_at;
        let Some(seen) = w.seen_input_at else {
            w.seen_input_at = Some(input);
            return;
        };
        if input > seen + 1.0 {
            if facts.config.modules.is_on_id(ModuleID::WELCOME_BACK, true)
                && input - seen + w.slept >= facts.config.modules.get(WelcomeBackModule::AFTER)
            {
                w.returned_at = Some(input);
                w.pending = true;
            }
            w.seen_input_at = Some(input);
            w.slept = 0.0;
        }
    }
}

impl Projection for WelcomeBackProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, _t: f64) {
        let mut w = facts.fact::<WelcomeBack>();
        if let Some(s) = stimulus.get::<MacSlept>() {
            w.slept += max(0.0, s.duration);
        }
        Self::note(&mut w, facts);
        if w != facts.fact::<WelcomeBack>() {
            facts.set_fact(w);
        }
    }

    fn tick(&mut self, facts: &mut BrainFacts, _t: f64) {
        let mut w = facts.fact::<WelcomeBack>();
        Self::note(&mut w, facts);
        w.returned_now = w.pending;
        w.pending = false;
        if w != facts.fact::<WelcomeBack>() {
            facts.set_fact(w);
        }
    }
}

/// An awake cat greets a return at once; a sleeping one greets as it wakes (`AsleepLifecycle`), so
/// this stays quiet while it sleeps (Nap Now and a pointer don't wake it: the key that does will
/// greet).
#[derive(Clone, Copy, Debug)]
pub struct WelcomeBackRule;

impl ReactionRule for WelcomeBackRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::welcome_back()]
    }

    fn tick(&self, facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        let w = facts.fact::<WelcomeBack>();
        if w.returned_now && w.greeted_at != w.returned_at && facts.asleep_since.is_none() {
            Some(Gesture::welcome_back())
        } else {
            None
        }
    }
}
