//! `Behavior/Modes/CommonStrategies.swift`.

use super::brain_facts::{ActivityClock, BrainFacts};
use super::strategies::{ActivityStrategy, GazeStrategy, ModeLifecycle, PoseContext, PoseStrategy};
use crate::animation::animation_layer::PawPair;
use crate::animation::pose::Pose;
use crate::behavior::activity::Activity;
use crate::behavior::activity_picker::ActivityPicker;
use crate::behavior::cat_brain::Gaze;
use crate::behavior::module::ModuleID;
use crate::geom::Point;
use crate::math::max;

/// No enter/exit effects; forced activities play as requested.
#[derive(Clone, Copy, Debug)]
pub struct NoLifecycle;

impl ModeLifecycle for NoLifecycle {}

// MARK: - Idle activities

/// Starts a weighted-random activity whenever the cat is free and the next one is due. With nothing
/// to pick (Idle life off) the clock stays as it is, so one starts as soon as there is.
#[derive(Clone, Copy, Debug)]
pub struct SpontaneousActivities {
    /// Prefer sleepy activities (more yawns) regardless of bedtime.
    pub always_sleepy: bool,
}

impl SpontaneousActivities {
    pub fn new(always_sleepy: bool) -> SpontaneousActivities {
        SpontaneousActivities { always_sleepy }
    }
}

impl ActivityStrategy for SpontaneousActivities {
    fn cancels_current_activity(&self) -> bool {
        false
    }

    fn tick(
        &self,
        clock: &mut ActivityClock,
        picker: &mut ActivityPicker,
        facts: &BrainFacts,
        t: f64,
    ) -> Option<Activity> {
        let due = t >= clock.activity_until && t >= clock.next_activity_at;
        if !due {
            return None;
        }
        let a = picker.next(self.always_sleepy || facts.bedtime)?;
        clock.activity_until = t + a.duration;
        clock.next_activity_at = clock.activity_until + picker.interval(facts.bedtime);
        Some(a)
    }
}

/// Busy: no activities, and the next one is pushed out so a backlog doesn't fire later.
#[derive(Clone, Copy, Debug)]
pub struct HoldOffActivities {
    pub cancels_current: bool,
}

impl HoldOffActivities {
    pub fn new(cancels_current: bool) -> HoldOffActivities {
        HoldOffActivities { cancels_current }
    }
}

impl ActivityStrategy for HoldOffActivities {
    fn cancels_current_activity(&self) -> bool {
        self.cancels_current
    }

    fn tick(
        &self,
        clock: &mut ActivityClock,
        _picker: &mut ActivityPicker,
        _facts: &BrainFacts,
        t: f64,
    ) -> Option<Activity> {
        clock.next_activity_at = max(clock.next_activity_at, t + 4.0);
        None
    }
}

/// Neither starts nor postpones activities (petting).
#[derive(Clone, Copy, Debug)]
pub struct PausedActivities;

impl ActivityStrategy for PausedActivities {
    fn cancels_current_activity(&self) -> bool {
        false
    }

    fn tick(
        &self,
        _clock: &mut ActivityClock,
        _picker: &mut ActivityPicker,
        _facts: &BrainFacts,
        _t: f64,
    ) -> Option<Activity> {
        None
    }
}

// MARK: - Gaze

/// Watches the last key pressed.
#[derive(Clone, Copy, Debug)]
pub struct LookAtLastKey;

impl GazeStrategy for LookAtLastKey {
    fn gaze(&self, facts: &BrainFacts) -> Gaze {
        facts
            .last_gaze_target
            .map(Gaze::Keyboard)
            .unwrap_or(Gaze::None)
    }
}

/// Follows the mouse pointer; with Idle life off, looks ahead.
#[derive(Clone, Copy, Debug)]
pub struct FollowPointer;

impl GazeStrategy for FollowPointer {
    fn gaze(&self, facts: &BrainFacts) -> Gaze {
        // Swift: `isOn(IdleLifeModule())`, whose default is on (the module itself is Task 8's).
        if !facts.config.modules.is_on_id(ModuleID::IDLE_LIFE, true) {
            return Gaze::None;
        }
        facts.last_pointer.map(Gaze::Pointer).unwrap_or(Gaze::None)
    }
}

/// Looks out of the screen at the person.
#[derive(Clone, Copy, Debug)]
pub struct LookAtUser;

impl GazeStrategy for LookAtUser {
    fn gaze(&self, _facts: &BrainFacts) -> Gaze {
        Gaze::User
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LookNowhere;

impl GazeStrategy for LookNowhere {
    fn gaze(&self, _facts: &BrainFacts) -> Gaze {
        Gaze::None
    }
}

// MARK: - Pose

/// Sitting upright, paws on the keyboard's top edge.
#[derive(Clone, Copy, Debug)]
pub struct NeutralPose;

impl PoseStrategy for NeutralPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        (
            Pose::new(&ctx.layout),
            PawPair::new(Some(ctx.layout.rest_paw_l), Some(ctx.layout.rest_paw_r)),
        )
    }
}
