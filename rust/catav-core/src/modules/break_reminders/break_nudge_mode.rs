//! `Modules/BreakReminders/BreakNudgeMode.swift`.

use super::break_conditions::BreakDue;
use crate::animation::animation_layer::PawPair;
use crate::animation::clips::{Clip, ClipID, ClipSpec};
use crate::animation::pose::Pose;
use crate::behavior::modes::common_strategies::NeutralPose;
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{StatusText, UsesPose};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec};
use crate::behavior::modes::priority::Rank;
use crate::behavior::modes::strategies::{AnimationLifecycle, PoseContext, PoseStrategy};
use crate::geom::Point;

impl ModeSpec {
    /// Stretching to suggest a break after a long typing session.
    pub fn break_nudge() -> ModeSpec {
        ModeSpec::new(Mode::BREAK_NUDGE)
            .with_parent(Mode::ATTENDING)
            .with_traits(vec![
                UsesPose::new(BreakNudgePose).into(),
                AnimationLifecycle::new(true, Some(ClipID::BIG_STRETCH), vec![]).into(),
                StatusText::new("Time for a stretch").into(),
            ])
            .with_entries(vec![Entry::ranked(BreakDue, Rank::WELLBEING)])
    }
}

/// Wide-eyed and alert, looking at the person.
#[derive(Clone, Copy, Debug)]
pub struct BreakNudgePose;

impl PoseStrategy for BreakNudgePose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = NeutralPose.base_pose(ctx);
        b.eye_open = 1.12;
        b.pupil = 0.85;
        b.ear_l = -0.15;
        b.ear_r = -0.15;
        (b, paws)
    }
}

impl ClipID {
    pub const BIG_STRETCH: ClipID = ClipID::new("bigStretch");
}

impl ClipSpec {
    /// A big stretch and a slow blink: time for a break.
    pub fn big_stretch() -> ClipSpec {
        ClipSpec::new("bigStretch", false, |a| Clip::stretch_clip(2.6, true, a))
    }
}
