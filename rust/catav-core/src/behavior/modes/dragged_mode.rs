//! `Behavior/Modes/DraggedMode.swift`.

use super::common_strategies::{HoldOffActivities, NeutralPose};
use super::conditions::IsDragged;
use super::mode::Mode;
use super::mode_traits::{StatusText, UsesActivities, UsesPose};
use super::mode_tree::{Entry, ModeSpec};
use super::priority::Rank;
use super::strategies::{AnimationLifecycle, FrameRatePreference, PoseContext, PoseStrategy};
use crate::animation::animation_layer::PawPair;
use crate::animation::layers::mode_pose_layer::AnticipatesGrab;
use crate::animation::pose::Pose;
use crate::geom::Point;

impl ModeSpec {
    /// Being carried to a new spot.
    pub fn dragged() -> ModeSpec {
        ModeSpec::new(Mode::DRAGGED)
            .with_parent(Mode::CAT)
            .with_traits(vec![
                UsesActivities::new(HoldOffActivities::new(true)).into(),
                UsesPose::new(DraggedPose).into(),
                AnticipatesGrab::new(false).into(),
                AnimationLifecycle::new(true, None, vec![]).into(),
                FrameRatePreference::ACTIVE.into(),
                StatusText::new("Being carried").into(),
            ])
            .with_entries(vec![Entry::ranked(IsDragged, Rank::PHYSICAL)])
    }
}

/// Held up: eyes wide, ears out, legs dangling, tail hanging.
#[derive(Clone, Copy, Debug)]
pub struct DraggedPose;

impl PoseStrategy for DraggedPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, _) = NeutralPose.base_pose(ctx);
        b.eye_open = 1.2;
        b.pupil = 0.95;
        b.ear_l = 0.35;
        b.ear_r = 0.35;
        b.body_lift = -3.0;
        b.tail_base = 1.45;
        b.tail_curl = 0.3;
        b.whiskers = 0.2;
        let l = ctx.layout;
        (
            b,
            PawPair::new(
                Some(l.shoulder_l + Point::new(-3.0, 24.0)),
                Some(l.shoulder_r + Point::new(3.0, 24.0)),
            ),
        )
    }
}
