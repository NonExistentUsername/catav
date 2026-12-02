//! `Behavior/Gestures/LandingGesture.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::gesture::Gesture;
use std::sync::LazyLock;

static LANDING: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "landing",
        ClipSpec::new("landing", false, |_| {
            Clip::new(
                0.42,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.06,
                        &[
                            (BodySquash, 0.28),
                            (BodyLift, 2.2),
                            (EarL, 0.15),
                            (EarR, 0.15),
                        ],
                    ),
                    ClipKey::new(0.42, &[]),
                ],
            )
        }),
    )
});

impl Gesture {
    /// Squashes a little on landing after being carried.
    pub fn landing() -> Gesture {
        LANDING.clone()
    }
}
