//! `Behavior/ActivityEngine.swift`.

use super::activity::Activity;
use super::activity_picker::ActivityPicker;
use super::modes::brain_facts::BrainFacts;
use super::modes::mode::Mode;
use super::modes::strategies::{ActivityStrategy, ModeLifecycle};
use super::senses::stimulus::{ActivityRequested, Stimulus};

/// Requested and spontaneous activities. A requested activity starts on the next tick (the mode may
/// redirect it); otherwise the mode's activity strategy may start one.
#[derive(Clone, Debug)]
pub(crate) struct ActivityEngine {
    picker: ActivityPicker,
    forced: Option<Activity>,
}

impl ActivityEngine {
    pub(crate) fn new(seed: u64, activities: Vec<Activity>) -> ActivityEngine {
        ActivityEngine {
            picker: ActivityPicker::new(seed, activities),
            forced: None,
        }
    }

    /// Activities the picker leaves out (their module is off). A requested one still plays.
    pub(crate) fn set_excluded(&mut self, excluded: Vec<Activity>) {
        self.picker.excluded = excluded;
    }

    pub(crate) fn receive(&mut self, stimulus: &dyn Stimulus) {
        if let Some(request) = stimulus.get::<ActivityRequested>() {
            self.forced = Some(request.activity.clone());
        }
    }

    /// Seconds until the next spontaneous activity (a draw from the picker's random stream).
    pub(crate) fn interval(&mut self, bedtime: bool) -> f64 {
        self.picker.interval(bedtime)
    }

    /// The activity that starts this tick, if any, the mode a requested one redirects to, and
    /// whether it was requested.
    pub(crate) fn tick(
        &mut self,
        lifecycle: &dyn ModeLifecycle,
        strategy: &dyn ActivityStrategy,
        facts: &mut BrainFacts,
        t: f64,
    ) -> (Option<Mode>, Option<Activity>, bool) {
        if let Some(f) = self.forced.take() {
            let redirected = lifecycle.redirect(&f, facts);
            facts.activity.activity_until = t + f.duration;
            facts.activity.next_activity_at =
                facts.activity.activity_until + self.picker.interval(facts.bedtime);
            return (redirected, Some(f), true);
        }
        let mut clock = facts.activity;
        let started = strategy.tick(&mut clock, &mut self.picker, facts, t);
        facts.activity = clock;
        (None, started, false)
    }
}
