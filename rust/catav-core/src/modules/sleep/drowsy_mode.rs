//! `Modules/Sleep/DrowsyMode.swift`.

use super::sleep_conditions::IdleBeyondDrowsyDelay;
use crate::animation::animation_layer::PawPair;
use crate::animation::pose::Pose;
use crate::behavior::modes::common_strategies::{NeutralPose, SpontaneousActivities};
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{StatusText, UsesActivities, UsesPose};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec};
use crate::behavior::modes::priority::Rank;
use crate::behavior::modes::strategies::{PoseContext, PoseStrategy};
use crate::geom::Point;

impl ModeSpec {
    /// Getting sleepy after a while without input.
    pub fn drowsy() -> ModeSpec {
        ModeSpec::new(Mode::DROWSY)
            .with_parent(Mode::RESTING)
            .with_traits(vec![
                UsesActivities::new(SpontaneousActivities::new(true)).into(),
                UsesPose::new(DrowsyPose).into(),
                StatusText::new("Getting sleepy").into(),
            ])
            .with_entries(vec![Entry::ranked(IdleBeyondDrowsyDelay, Rank::AMBIENT)])
    }
}

/// Heavy lids, head sinking, ears relaxed.
#[derive(Clone, Copy, Debug)]
pub struct DrowsyPose;

impl PoseStrategy for DrowsyPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = NeutralPose.base_pose(ctx);
        b.eye_open = 0.55;
        b.lid_tilt = 0.18;
        b.head_offset.dy = 2.5;
        b.ear_l = 0.15;
        b.ear_r = 0.15;
        b.pupil = 0.55;
        (b, paws)
    }
}
