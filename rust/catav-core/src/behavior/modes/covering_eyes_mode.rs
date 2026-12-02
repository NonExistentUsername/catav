//! `Behavior/Modes/CoveringEyesMode.swift`.

use super::common_strategies::{HoldOffActivities, LookNowhere, NeutralPose};
use super::conditions::SecureInputWatched;
use super::mode::Mode;
use super::mode_traits::{StatusText, UsesActivities, UsesGaze, UsesPose};
use super::mode_tree::{Entry, ModeSpec};
use super::priority::Rank;
use super::strategies::{AnimationLifecycle, FrameRatePreference, PoseContext, PoseStrategy};
use crate::animation::animation_layer::PawPair;
use crate::animation::layers::blink_layer::Blinking;
use crate::animation::pose::Pose;
use crate::geom::Point;
use std::f64::consts::PI;

impl ModeSpec {
    /// Paws over its eyes while the person types into a password field.
    pub fn covering_eyes() -> ModeSpec {
        ModeSpec::new(Mode::COVERING_EYES)
            .with_parent(Mode::ATTENDING)
            .with_traits(vec![
                UsesActivities::new(HoldOffActivities::new(true)).into(),
                UsesGaze::new(LookNowhere).into(),
                UsesPose::new(CoveringEyesPose).into(),
                Blinking::new(false).into(),
                AnimationLifecycle::new(true, None, vec![]).into(),
                FrameRatePreference::ACTIVE.into(),
                StatusText::new("Not looking").into(),
            ])
            .with_entries(vec![Entry::ranked(SecureInputWatched, Rank::SAFETY)])
    }
}

/// Head ducked, ears back, both paws over the eyes, with a small shy fidget.
#[derive(Clone, Copy, Debug)]
pub struct CoveringEyesPose;

impl PoseStrategy for CoveringEyesPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, _) = NeutralPose.base_pose(ctx);
        b.eye_open = 0.0;
        b.head_offset.dy = 5.0;
        b.shoulder_lift = -8.0;
        b.cover_eyes = 1.0;
        b.ear_l = 0.38;
        b.ear_r = 0.38;
        b.whiskers = 0.2;
        b.paw_scale = 1.25;
        b.head_tilt = 0.03 * (2.0 * PI * ctx.now / 5.0).sin();
        let l = ctx.layout;
        (
            b,
            PawPair::new(
                Some(l.eye_l + Point::new(1.0, 5.0)),
                Some(l.eye_r + Point::new(-1.0, 5.0)),
            ),
        )
    }
}
