//! `Modules/Reactions/EarsFlatGesture.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::gesture::Gesture;
use std::sync::LazyLock;

static EARS_FLAT: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "earsFlat",
        ClipSpec::new("earsFlat", false, |_| {
            Clip::new(
                1.25,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.12,
                        &[
                            (EarL, 0.75),
                            (EarR, 0.75),
                            (Whiskers, 0.45),
                            (Pupil, -0.2),
                            (HeadY, 1.5),
                        ],
                    ),
                    ClipKey::new(
                        0.9,
                        &[
                            (EarL, 0.7),
                            (EarR, 0.7),
                            (Whiskers, 0.4),
                            (Pupil, -0.18),
                            (HeadY, 1.5),
                        ],
                    ),
                    ClipKey::new(1.25, &[]),
                ],
            )
        }),
    )
});

impl Gesture {
    /// Ears go back during a delete spree.
    pub fn ears_flat() -> Gesture {
        EARS_FLAT.clone()
    }
}
