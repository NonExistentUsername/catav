//! `Modules/Popcorn/PopcornActivities.swift`.

use crate::animation::clips::{
    Clip, ClipKey, ClipMarker, ClipSpec, PoseChannel, PoseChannel::*, merging,
};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static EAT_POPCORN: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "eatPopcorn",
        0.0,
        0.0,
        ClipSpec::new("eatPopcorn", false, |a| {
            let look: &[(PoseChannel, f64)] = &[
                (PawLWeight, 1.0),
                (HeadX, -1.6),
                (HeadTilt, -0.05),
                (GazeX, -0.7),
                (GazeY, 0.45),
            ];
            let lift: &[(PoseChannel, f64)] = &[(PawLWeight, 1.0), (HeadY, 1.5), (EyeOpen, -0.15)];
            Clip::new(
                1.6,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.32, look).paw_l(a.paw_l(52.0, 80.0)),
                    ClipKey::new(0.44, &merging(look, &[(ShoulderLift, 0.3)]))
                        .paw_l(a.paw_l(50.0, 82.5)),
                    ClipKey::new(0.8, lift).paw_l(a.mouth(95.0, 82.0)),
                    ClipKey::new(0.92, &merging(lift, &[(MouthOpen, 0.55), (EyeOpen, -0.35)]))
                        .paw_l(a.mouth(97.0, 79.0)),
                    ClipKey::new(
                        1.04,
                        &[
                            (PawLWeight, 0.6),
                            (MouthOpen, 0.0),
                            (HeadY, 1.0),
                            (EyeOpen, -0.3),
                            (Whiskers, 0.15),
                        ],
                    ),
                    ClipKey::new(
                        1.16,
                        &[
                            (PawLWeight, 0.2),
                            (MouthOpen, 0.25),
                            (HeadY, 0.5),
                            (EyeSmile, 0.3),
                            (Whiskers, 0.2),
                        ],
                    ),
                    ClipKey::new(
                        1.28,
                        &[(MouthOpen, 0.0), (EyeSmile, 0.35), (Whiskers, 0.15)],
                    ),
                    ClipKey::new(1.4, &[(MouthOpen, 0.2), (EyeSmile, 0.3)]),
                    ClipKey::new(1.6, &[]),
                ],
            )
            .with_markers(vec![
                ClipMarker::new("grab", 0.44),
                ClipMarker::new("eat", 0.92),
            ])
        }),
    )
    .with_wakes(false)
});

static REFILL_POPCORN: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "refillPopcorn",
        0.0,
        0.0,
        Activity::refill_clip("refillPopcorn"),
    )
    .with_wakes(false)
});

impl Activity {
    /// A piece of popcorn: paw into the bucket, up to the mouth, a few chews. Only while watching.
    /// The kernel in the paw is drawn by the bucket (between the clip's "grab" and "eat" markers;
    /// see `SnackMotionLayer`).
    pub fn eat_popcorn() -> Activity {
        EAT_POPCORN.clone()
    }

    /// A quick peek into the empty bucket while it goes down for a refill and comes back full.
    pub fn refill_popcorn() -> Activity {
        REFILL_POPCORN.clone()
    }

    /// The quick peek a refill plays (popcorn and tea share it); the cup is out of sight at
    /// "bottom".
    pub fn refill_clip(name: &'static str) -> ClipSpec {
        ClipSpec::new(name, false, |_| {
            let peek: &[(PoseChannel, f64)] = &[
                (HeadX, -2.2),
                (HeadY, 2.2),
                (HeadTilt, -0.08),
                (GazeX, -0.85),
                (GazeY, 0.8),
                (BodyLean, -0.25),
                (EarL, -0.2),
                (EarR, -0.2),
            ];
            Clip::new(
                1.0,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.22, peek),
                    ClipKey::new(0.6, peek),
                    ClipKey::new(
                        0.78,
                        &[(HeadY, -0.8), (EyeOpen, 0.12), (EarL, -0.25), (EarR, -0.25)],
                    ),
                    ClipKey::new(1.0, &[]),
                ],
            )
            .with_markers(vec![ClipMarker::new("bottom", 0.45)])
        })
    }
}
