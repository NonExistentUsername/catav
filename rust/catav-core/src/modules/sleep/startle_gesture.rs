//! `Modules/Sleep/StartleGesture.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::gesture::Gesture;
use std::sync::LazyLock;

static STARTLE: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "startle",
        ClipSpec::new("startle", false, |_| {
            Clip::new(
                0.55,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.08,
                        &[
                            (BodyLift, -4.0),
                            (EyeOpen, 0.28),
                            (Pupil, 0.55),
                            (EarL, -0.4),
                            (EarR, -0.4),
                            (Whiskers, -0.2),
                        ],
                    ),
                    ClipKey::new(
                        0.25,
                        &[
                            (BodyLift, -1.5),
                            (EyeOpen, 0.2),
                            (Pupil, 0.45),
                            (EarL, -0.3),
                            (EarR, -0.3),
                        ],
                    ),
                    ClipKey::new(0.55, &[]),
                ],
            )
        }),
    )
});

impl Gesture {
    /// Jolts awake when a key wakes it.
    pub fn startle() -> Gesture {
        STARTLE.clone()
    }
}
