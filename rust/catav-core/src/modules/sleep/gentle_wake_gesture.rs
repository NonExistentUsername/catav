//! `Modules/Sleep/GentleWakeGesture.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::gesture::Gesture;
use std::sync::LazyLock;

static GENTLE_WAKE: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "gentleWake",
        ClipSpec::new("gentleWake", false, |_| {
            Clip::new(
                1.7,
                vec![
                    ClipKey::new(0.0, &[(EyeOpen, -0.6), (EarL, 0.2), (EarR, 0.2)]),
                    ClipKey::new(
                        0.5,
                        &[
                            (EyeOpen, -0.5),
                            (MouthOpen, 0.55),
                            (HeadY, -1.5),
                            (EarL, 0.25),
                            (EarR, 0.25),
                        ],
                    ),
                    ClipKey::new(
                        0.9,
                        &[
                            (EyeOpen, -0.2),
                            (MouthOpen, 0.1),
                            (BodyLift, -2.5),
                            (ShoulderLift, -2.0),
                        ],
                    ),
                    ClipKey::new(1.7, &[]),
                ],
            )
        }),
    )
});

impl Gesture {
    /// Wakes slowly, with a small yawn and a stretch of the shoulders.
    pub fn gentle_wake() -> Gesture {
        GENTLE_WAKE.clone()
    }
}
