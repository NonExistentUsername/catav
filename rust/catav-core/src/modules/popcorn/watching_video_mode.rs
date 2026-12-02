//! `Modules/Popcorn/WatchingVideoMode.swift`.

use super::popcorn_snacking::PopcornSnacking;
use crate::animation::animation_layer::PawPair;
use crate::animation::pose::Pose;
use crate::behavior::modes::common_strategies::{LookAtUser, NeutralPose};
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{StatusText, UsesActivities, UsesGaze, UsesPose};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec};
use crate::behavior::modes::strategies::{FrameRatePreference, PoseContext, PoseStrategy};
use crate::geom::Point;

impl Mode {
    pub const WATCHING_VIDEO: Mode = Mode::new("watchingVideo");
}

impl ModeSpec {
    /// Watching a video with the person, snacking on popcorn. Above sleep, so the cat stays awake;
    /// below typing, petting and being carried.
    pub fn watching_video() -> ModeSpec {
        ModeSpec::new(Mode::WATCHING_VIDEO)
            .with_parent(Mode::AWAKE)
            .with_traits(vec![
                UsesPose::new(WatchingVideoPose).into(),
                UsesGaze::new(LookAtUser).into(),
                UsesActivities::new(PopcornSnacking).into(),
                FrameRatePreference::CALM.into(),
                StatusText::new("Watching with you").into(),
            ])
            .with_entries(vec![Entry::watching_video()])
    }
}

/// A calm, attentive sit: ears a little forward, pupils wide in the screen's glow.
#[derive(Clone, Copy, Debug)]
pub struct WatchingVideoPose;

impl PoseStrategy for WatchingVideoPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = NeutralPose.base_pose(ctx);
        b.pupil = 0.62;
        b.ear_l = -0.08;
        b.ear_r = -0.08;
        b.head_offset.dy += 1.0;
        (b, paws)
    }
}
