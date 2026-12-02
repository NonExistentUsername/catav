//! `Modules/Music/ListeningModes.swift`.

use super::music_fact::Music;
use crate::animation::animation_layer::{
    AnimationContext, AnimationFrame, AnimationLayer, PawPair,
};
use crate::animation::pose::Pose;
use crate::behavior::modes::common_strategies::{HoldOffActivities, NeutralPose};
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{StatusText, UsesActivities, UsesPose};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec, ResolvedMode};
use crate::behavior::modes::priority::Rank;
use crate::behavior::modes::strategies::{FrameRatePreference, PoseContext, PoseStrategy, When};
use crate::geom::Point;
use crate::math::{max, min};
use crate::modules::headphones::headphones_fact::HeadphonesWorn;
use std::f64::consts::PI;

impl Mode {
    pub const LISTENING: Mode = Mode::new("listening");
    pub const LISTENING_WITH_HEADPHONES: Mode = Mode::new("listeningWithHeadphones");
}

impl ModeSpec {
    /// Music playing (5 s in), the person not typing: a gentle head bob (`MusicBobLayer`).
    pub fn listening() -> ModeSpec {
        ModeSpec::new(Mode::LISTENING)
            .with_parent(Mode::RESTING)
            .with_traits(vec![
                UsesActivities::new(HoldOffActivities::new(false)).into(),
                FrameRatePreference::CALM.into(),
                StatusText::new("Listening along").into(),
            ])
            .with_entries(vec![Entry::ranked(
                When::new("MusicPlaying", |f, t| {
                    f.fact::<Music>().playing(t) && !f.fact::<HeadphonesWorn>().on
                }),
                Rank::AMBIENT
                    .above(&[Mode::DROWSY, Mode::BATTERY_LOW])
                    .below(&[Mode::BATTERY_FLAT, Mode::LISTENING_WITH_HEADPHONES]),
            )])
    }

    /// The same with headphones on: eyes closed, a slow sway.
    pub fn listening_with_headphones() -> ModeSpec {
        ModeSpec::new(Mode::LISTENING_WITH_HEADPHONES)
            .with_parent(Mode::RESTING)
            .with_traits(vec![
                UsesActivities::new(HoldOffActivities::new(false)).into(),
                FrameRatePreference::CALM.into(),
                UsesPose::new(EyesClosedListening).into(),
                StatusText::new("Lost in the music").into(),
            ])
            .with_entries(vec![Entry::ranked(
                When::new("MusicInHeadphones", |f, t| {
                    f.fact::<Music>().playing(t) && f.fact::<HeadphonesWorn>().on
                }),
                Rank::AMBIENT
                    .above(&[Mode::DROWSY, Mode::BATTERY_LOW, Mode::LISTENING])
                    .below(&[Mode::BATTERY_FLAT]),
            )])
    }
}

/// Eyes closed in a small smile.
#[derive(Clone, Copy, Debug)]
pub struct EyesClosedListening;

impl PoseStrategy for EyesClosedListening {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = NeutralPose.base_pose(ctx);
        b.eye_open = 0.05;
        b.eye_smile = 0.4;
        b.ear_l = -0.05;
        b.ear_r = -0.05;
        (b, paws)
    }
}

/// Listening: a steady head bob at about 100 bpm (0.6 s); with headphones a slower sway (1.2 s).
/// Fades in over half a second.
#[derive(Clone, Debug, Default)]
pub(crate) struct MusicBobLayer {
    since: Option<f64>,
    sway: bool,
}

impl AnimationLayer for MusicBobLayer {
    fn enter(&mut self, mode: &ResolvedMode, _previous: &ResolvedMode, ctx: &mut AnimationContext) {
        let listening = mode.path.contains(&Mode::LISTENING);
        let headphones = mode.path.contains(&Mode::LISTENING_WITH_HEADPHONES);
        self.since = if listening || headphones {
            Some(ctx.now)
        } else {
            None
        };
        self.sway = headphones;
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let Some(since) = self.since else {
            return;
        };
        let t = ctx.now - since;
        let fade = min(1.0, t / 0.5) * ctx.motion();
        if self.sway {
            let ph = 2.0 * PI * t / 1.2;
            frame.pose.head_tilt += 0.06 * ph.sin() * fade;
            frame.pose.head_offset.dx += 1.0 * ph.sin() * fade;
        } else {
            let ph = 2.0 * PI * t / 0.6;
            frame.pose.head_offset.dy += 1.2 * max(0.0, ph.sin()) * fade;
            frame.pose.head_tilt += 0.03 * (ph / 2.0).sin() * fade;
        }
    }
}
