//! `Behavior/Modes/TypingMode.swift`.

use super::common_strategies::{HoldOffActivities, LookAtLastKey, NeutralPose};
use super::conditions::KeyedRecently;
use super::mode::Mode;
use super::mode_traits::{ShowsFocus, StatusText, UsesActivities, UsesGaze, UsesPose};
use super::mode_tree::{Entry, ModeSpec};
use super::priority::Rank;
use super::strategies::{AnimationLifecycle, FrameRatePreference, PoseContext, PoseStrategy};
use crate::animation::animation_layer::PawPair;
use crate::animation::pose::Pose;
use crate::geom::Point;

impl ModeSpec {
    /// Typing along with the person, key for key.
    pub fn typing() -> ModeSpec {
        ModeSpec::new(Mode::TYPING)
            .with_parent(Mode::AWAKE)
            .with_traits(vec![
                UsesActivities::new(HoldOffActivities::new(true)).into(),
                UsesGaze::new(LookAtLastKey).into(),
                ShowsFocus::new(true).into(),
                UsesPose::new(TypingPose).into(),
                AnimationLifecycle::new(true, None, vec![]).into(),
                FrameRatePreference::ACTIVE.into(),
                StatusText::new("Typing with you").into(),
            ])
            .with_entries(vec![Entry::ranked(KeyedRecently, Rank::WORK)])
    }
}

/// Attentive, ears slightly forward; in the zone: ears back, pupils narrow, eyes a little lidded.
#[derive(Clone, Copy, Debug)]
pub struct TypingPose;

impl PoseStrategy for TypingPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = NeutralPose.base_pose(ctx);
        b.ear_l = -0.08;
        b.ear_r = -0.08;
        b.pupil = 0.4;
        b.head_offset.dy = 1.0;
        if ctx.in_zone {
            b.ear_l = -0.2;
            b.ear_r = -0.2;
            b.pupil = 0.18;
            b.whiskers = -0.1;
            b.lid_tilt = -0.08;
            b.eye_open = 0.9;
        }
        (b, paws)
    }
}
