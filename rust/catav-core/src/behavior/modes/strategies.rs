//! `Behavior/Modes/Strategies.swift`.

use super::brain_facts::{ActivityClock, BrainFacts};
use super::mode::Mode;
use crate::animation::animation_layer::PawPair;
use crate::animation::clips::ClipID;
use crate::animation::pose::Pose;
use crate::behavior::activity::Activity;
use crate::behavior::activity_picker::ActivityPicker;
use crate::behavior::cat_brain::Gaze;
use crate::behavior::gesture::Gesture;
use crate::geom::Point;
use crate::layout::CatLayout;
use std::any::Any;
use std::sync::Arc;

/// Swift's `String(describing: T.self)`: the type's bare name, the last path segment of
/// `std::any::type_name` (generic arguments dropped).
pub fn bare_type_name<T: ?Sized>() -> &'static str {
    let full = std::any::type_name::<T>();
    let head = full.split('<').next().unwrap_or(full);
    head.rsplit("::").next().unwrap_or(head)
}

// MARK: - Transitions

/// The condition of one transition. Pure: it only reads the facts.
pub trait Condition: Send + Sync {
    /// What the decision trace calls it. Defaults to the type's name.
    fn name(&self) -> &'static str {
        bare_type_name::<Self>()
    }
    fn holds(&self, facts: &BrainFacts, t: f64) -> bool;
}

/// The closure of a `When`.
type Predicate = dyn Fn(&BrainFacts, f64) -> bool + Send + Sync;

/// A condition in one line: a name for the trace and a closure over the facts.
#[derive(Clone)]
pub struct When {
    name: &'static str,
    predicate: Arc<Predicate>,
}

impl When {
    pub fn new(
        name: &'static str,
        holds: impl Fn(&BrainFacts, f64) -> bool + Send + Sync + 'static,
    ) -> When {
        When {
            name,
            predicate: Arc::new(holds),
        }
    }
}

impl Condition for When {
    fn name(&self) -> &'static str {
        self.name
    }

    fn holds(&self, facts: &BrainFacts, t: f64) -> bool {
        (self.predicate)(facts, t)
    }
}

// MARK: - Brain strategies

/// Side effects a mode asks the brain to perform when it is entered or left.
#[derive(Clone, PartialEq, Debug)]
pub enum BrainEffect {
    /// Emit a gesture before any other this tick.
    GestureFirst(Gesture),
    CancelCurrentActivity,
    ReleaseAllHolds,
    RescheduleActivities,
}

/// What happens on entering and leaving a mode, and how it treats a forced (requested) activity.
pub trait ModeLifecycle: Any + Send + Sync {
    /// Every gesture its effects can play, so the catalog can check their clips.
    fn gestures(&self) -> Vec<Gesture> {
        vec![]
    }
    fn did_enter(&self, _previous: Mode, _facts: &mut BrainFacts, _t: f64) -> Vec<BrainEffect> {
        vec![]
    }
    fn will_exit(&self, _next: Mode, _facts: &mut BrainFacts, _t: f64) -> Vec<BrainEffect> {
        vec![]
    }
    /// A mode to switch to when an activity is forced while in this mode, if any.
    fn redirect(&self, _forced: &Activity, _facts: &mut BrainFacts) -> Option<Mode> {
        None
    }
}

/// When spontaneous activities (grooming, yawns, …) may start.
pub trait ActivityStrategy: Any + Send + Sync {
    /// Ends the current activity every tick the mode is active.
    fn cancels_current_activity(&self) -> bool;
    /// Called on ticks without a forced activity; returns an activity to start, if any. It only reads
    /// the facts: a count it needs (popcorn's bites) is kept by a projection, which hears each start
    /// as `ActivityStarted`.
    fn tick(
        &self,
        clock: &mut ActivityClock,
        picker: &mut ActivityPicker,
        facts: &BrainFacts,
        t: f64,
    ) -> Option<Activity>;
}

/// Where the cat looks.
pub trait GazeStrategy: Any + Send + Sync {
    fn gaze(&self, facts: &BrainFacts) -> Gaze;
}

// MARK: - Animation strategies

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PoseContext {
    pub layout: CatLayout,
    pub now: f64,
    pub in_zone: bool,
}

impl PoseContext {
    pub fn new(layout: CatLayout, now: f64, in_zone: bool) -> PoseContext {
        PoseContext {
            layout,
            now,
            in_zone,
        }
    }
}

/// The mode's resting pose and where free paws go (springs smooth toward it).
pub trait PoseStrategy: Any + Send + Sync {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>);
}

/// Clips started or cleared when the mode is entered or left.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct AnimationLifecycle {
    /// Entering ends running activity clips and kneading.
    pub clears_activity_clips_on_enter: bool,
    pub clip_on_enter: Option<ClipID>,
    pub clips_cleared_on_exit: Vec<ClipID>,
}

impl AnimationLifecycle {
    pub fn new(
        clears_activity_clips_on_enter: bool,
        clip_on_enter: Option<ClipID>,
        clips_cleared_on_exit: Vec<ClipID>,
    ) -> AnimationLifecycle {
        AnimationLifecycle {
            clears_activity_clips_on_enter,
            clip_on_enter,
            clips_cleared_on_exit,
        }
    }
}

// MARK: - Presentation

/// How often the cat redraws in this mode.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FrameRatePreference {
    pub minimum: f32,
    pub maximum: f32,
    pub preferred: f32,
}

impl FrameRatePreference {
    pub const fn new(minimum: f32, maximum: f32, preferred: f32) -> FrameRatePreference {
        FrameRatePreference {
            minimum,
            maximum,
            preferred,
        }
    }

    pub const SLEEPING: FrameRatePreference = FrameRatePreference::new(8.0, 12.0, 10.0);
    pub const CALM: FrameRatePreference = FrameRatePreference::new(20.0, 60.0, 30.0);
    pub const ACTIVE: FrameRatePreference = FrameRatePreference::new(30.0, 60.0, 60.0);
}
