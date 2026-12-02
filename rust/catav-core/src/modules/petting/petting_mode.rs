//! `Modules/Petting/PettingMode.swift`.

use super::petting_conditions::StrokeLingers;
use crate::animation::animation_layer::PawPair;
use crate::animation::clips::{Clip, ClipID, ClipKey, ClipSpec, PoseChannel::*};
use crate::animation::layers::breathing_layer::Breathing;
use crate::animation::layers::clip_layer::Kneading;
use crate::animation::layers::purr_layer::PurrTremble;
use crate::animation::pose::Pose;
use crate::behavior::modes::common_strategies::{NeutralPose, PausedActivities};
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{Purrs, StatusText, UsesActivities, UsesPose};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec};
use crate::behavior::modes::priority::Rank;
use crate::behavior::modes::strategies::{
    AnimationLifecycle, FrameRatePreference, PoseContext, PoseStrategy,
};
use crate::behavior::modes::r#trait::Trait;
use crate::geom::Point;

impl ModeSpec {
    /// Being stroked: purring and kneading.
    pub fn petting() -> ModeSpec {
        ModeSpec::new(Mode::PETTING)
            .with_parent(Mode::ATTENDING)
            .with_traits(vec![
                UsesActivities::new(PausedActivities).into(),
                Purrs::new(true).into(),
                UsesPose::new(PettingPose).into(),
                // Swift's `Breathing(scale: 1.3)`: the other fields at their defaults.
                Breathing {
                    scale: 1.3,
                    ..Breathing::standard()
                }
                .into(),
                PurrTremble::new(true).into(),
                Kneading::new(Some(2.5)).into(),
                AnimationLifecycle::new(false, None, vec![ClipID::KNEAD]).into(),
                FrameRatePreference::ACTIVE.into(),
                StatusText::new("Purring").into(),
            ])
            .with_entries(vec![Entry::ranked(StrokeLingers, Rank::ATTENTION)])
    }
}

/// Eyes squeezed into happy crescents, head tilted into the hand.
#[derive(Clone, Copy, Debug)]
pub struct PettingPose;

impl PoseStrategy for PettingPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = NeutralPose.base_pose(ctx);
        b.eye_open = 0.3;
        b.eye_smile = 0.8;
        b.ear_l = 0.12;
        b.ear_r = 0.12;
        b.pupil = 0.7;
        b.head_tilt = 0.08;
        (b, paws)
    }
}

impl ClipID {
    pub const KNEAD: ClipID = ClipID::new("knead");
}

impl ClipSpec {
    /// Paws knead alternately while being petted (loops).
    pub fn knead() -> ClipSpec {
        ClipSpec::new("knead", false, |a| {
            let both = &[(PawLWeight, 1.0), (PawRWeight, 1.0)];
            Clip::new(
                0.9,
                vec![
                    ClipKey::new(0.0, both)
                        .paw_l(a.paw_l(89.0, 113.5))
                        .paw_r(a.paw_r(111.0, 108.5)),
                    ClipKey::new(0.45, both)
                        .paw_l(a.paw_l(89.0, 108.5))
                        .paw_r(a.paw_r(111.0, 113.5)),
                    ClipKey::new(0.9, both)
                        .paw_l(a.paw_l(89.0, 113.5))
                        .paw_r(a.paw_r(111.0, 108.5)),
                ],
            )
            .looping()
        })
    }
}
