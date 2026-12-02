//! `Modules/NewYear/NewYearsEveMode.swift`.

use super::new_year_clock::NewYearClock;
use super::new_year_fact::NewYearFact;
use crate::animation::animation_layer::PawPair;
use crate::animation::pose::Pose;
use crate::behavior::activity::Activity;
use crate::behavior::activity_picker::ActivityPicker;
use crate::behavior::modes::brain_facts::{ActivityClock, BrainFacts};
use crate::behavior::modes::common_strategies::{LookAtUser, NeutralPose};
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{StatusText, UsesActivities, UsesGaze, UsesPose};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec};
use crate::behavior::modes::priority::Rank;
use crate::behavior::modes::strategies::{
    ActivityStrategy, Condition, FrameRatePreference, PoseContext, PoseStrategy,
};
use crate::geom::Point;
use std::ops::Range;

impl Mode {
    pub const NEW_YEARS_EVE: Mode = Mode::new("newYearsEve");
}

/// The last half minute of the year and the first minute of the next, while the fireworks evening
/// applies (New Year and Fireworks on).
#[derive(Clone, Copy, Debug)]
pub struct MidnightNear;

impl MidnightNear {
    pub const WINDOW: Range<f64> = -30.0..60.0;
}

impl Condition for MidnightNear {
    fn holds(&self, facts: &BrainFacts, t: f64) -> bool {
        NewYearClock::seconds_from_midnight(facts, t)
            .map(|s| Self::WINDOW.contains(&s))
            .unwrap_or(false)
    }
}

impl ModeSpec {
    /// Counting down with the person: awake (a sleeping cat is called up, never against Nap Now),
    /// eyes bright, looking out; at midnight it holds up a sparkler. Typing outranks it, so the
    /// fireworks and countdown play while the cat's own moments wait.
    pub fn new_years_eve() -> ModeSpec {
        ModeSpec::new(Mode::NEW_YEARS_EVE)
            .with_parent(Mode::AWAKE)
            .with_traits(vec![
                UsesPose::new(NewYearsEvePose).into(),
                UsesGaze::new(LookAtUser).into(),
                UsesActivities::new(MidnightActivities).into(),
                StatusText::new("Counting down to the New Year").into(),
                FrameRatePreference::CALM.into(),
            ])
            .with_entries(vec![Entry::ranked(
                MidnightNear,
                Rank::REST.above(&[Mode::ASLEEP, Mode::WATCHING_VIDEO, Mode::ROUTINE]),
            )])
    }
}

/// Bright eyes, round pupils, ears forward, a hint of a smile.
#[derive(Clone, Copy, Debug)]
pub struct NewYearsEvePose;

impl PoseStrategy for NewYearsEvePose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = NeutralPose.base_pose(ctx);
        b.eye_open = 1.12;
        b.pupil = 0.75;
        b.ear_l = -0.15;
        b.ear_r = -0.15;
        b.eye_smile = 0.15;
        (b, paws)
    }
}

/// At midnight (within the first 50 s of the year), the sparkler, once per evening.
#[derive(Clone, Copy, Debug)]
pub struct MidnightActivities;

impl ActivityStrategy for MidnightActivities {
    fn cancels_current_activity(&self) -> bool {
        false
    }

    fn tick(
        &self,
        clock: &mut ActivityClock,
        _picker: &mut ActivityPicker,
        facts: &BrainFacts,
        t: f64,
    ) -> Option<Activity> {
        let (seconds, seed) = NewYearClock::evening(facts, t)?;
        let due = (0.0..50.0).contains(&seconds)
            && facts.fact::<NewYearFact>().sparkler_evening != Some(seed)
            && t >= clock.activity_until;
        if !due {
            return None;
        }
        let sparkler = Activity::hold_sparkler();
        clock.activity_until = t + sparkler.duration;
        clock.next_activity_at = clock.activity_until + 4.0;
        Some(sparkler)
    }
}
