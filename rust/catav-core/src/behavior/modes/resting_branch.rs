//! `Behavior/Modes/RestingBranch.swift`.

use super::common_strategies::{FollowPointer, SpontaneousActivities};
use super::mode::Mode;
use super::mode_traits::{UsesActivities, UsesGaze};
use super::mode_tree::ModeSpec;

impl ModeSpec {
    /// Nothing going on: the cat lives its own little life.
    pub fn resting() -> ModeSpec {
        ModeSpec::new(Mode::RESTING)
            .with_parent(Mode::AWAKE)
            .with_traits(vec![
                UsesActivities::new(SpontaneousActivities::new(false)).into(),
                UsesGaze::new(FollowPointer).into(),
            ])
    }
}
