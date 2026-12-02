//! `Behavior/Modes/ModeTraits.swift`: brain and presentation traits. Animation traits live with
//! the layer that reads them (`animation/layers/`).

use super::common_strategies::{HoldOffActivities, LookNowhere, NeutralPose, NoLifecycle};
use super::strategies::{
    ActivityStrategy, AnimationLifecycle, FrameRatePreference, GazeStrategy, ModeLifecycle,
    PoseStrategy,
};
use super::r#trait::Trait;
use std::sync::Arc;

/// What happens on entering and leaving the mode.
#[derive(Clone)]
pub struct UsesLifecycle {
    pub strategy: Arc<dyn ModeLifecycle>,
}

impl UsesLifecycle {
    pub fn new(strategy: impl ModeLifecycle) -> UsesLifecycle {
        UsesLifecycle {
            strategy: Arc::new(strategy),
        }
    }
}

impl Trait for UsesLifecycle {
    fn standard() -> UsesLifecycle {
        UsesLifecycle::new(NoLifecycle)
    }
}

/// When spontaneous activities may start.
#[derive(Clone)]
pub struct UsesActivities {
    pub strategy: Arc<dyn ActivityStrategy>,
}

impl UsesActivities {
    pub fn new(strategy: impl ActivityStrategy) -> UsesActivities {
        UsesActivities {
            strategy: Arc::new(strategy),
        }
    }
}

impl Trait for UsesActivities {
    fn standard() -> UsesActivities {
        UsesActivities::new(HoldOffActivities::new(false))
    }
}

/// Where the cat looks.
#[derive(Clone)]
pub struct UsesGaze {
    pub strategy: Arc<dyn GazeStrategy>,
}

impl UsesGaze {
    pub fn new(strategy: impl GazeStrategy) -> UsesGaze {
        UsesGaze {
            strategy: Arc::new(strategy),
        }
    }
}

impl Trait for UsesGaze {
    fn standard() -> UsesGaze {
        UsesGaze::new(LookNowhere)
    }
}

/// The mode's resting pose.
#[derive(Clone)]
pub struct UsesPose {
    pub strategy: Arc<dyn PoseStrategy>,
}

impl UsesPose {
    pub fn new(strategy: impl PoseStrategy) -> UsesPose {
        UsesPose {
            strategy: Arc::new(strategy),
        }
    }
}

impl Trait for UsesPose {
    fn standard() -> UsesPose {
        UsesPose::new(NeutralPose)
    }
}

/// The cat purrs (sound and whisker tremble).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Purrs {
    pub on: bool,
}

impl Purrs {
    pub const fn new(on: bool) -> Purrs {
        Purrs { on }
    }
}

impl Trait for Purrs {
    fn standard() -> Purrs {
        Purrs::new(false)
    }
}

/// Reports the in-the-zone focus while in this mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ShowsFocus {
    pub on: bool,
}

impl ShowsFocus {
    pub const fn new(on: bool) -> ShowsFocus {
        ShowsFocus { on }
    }
}

impl Trait for ShowsFocus {
    fn standard() -> ShowsFocus {
        ShowsFocus::new(false)
    }
}

/// The menu's status line for the mode.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct StatusText {
    pub text: &'static str,
}

impl StatusText {
    pub const fn new(text: &'static str) -> StatusText {
        StatusText { text }
    }
}

impl Trait for StatusText {
    fn standard() -> StatusText {
        StatusText::new("Keeping you company")
    }
}

impl Trait for FrameRatePreference {
    fn standard() -> FrameRatePreference {
        FrameRatePreference::CALM
    }
}

impl Trait for AnimationLifecycle {
    fn standard() -> AnimationLifecycle {
        AnimationLifecycle::default()
    }
}
