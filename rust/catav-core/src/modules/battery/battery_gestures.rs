//! `Modules/Battery/BatteryGestures.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::priority::Priority;
use std::sync::LazyLock;

static PERK_UP: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "perkUp",
        ClipSpec::new("perkUp", false, |_| {
            Clip::new(
                1.0,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.15,
                        &[
                            (EarL, -0.4),
                            (EarR, -0.4),
                            (EyeOpen, 0.3),
                            (Pupil, 0.2),
                            (BodyLift, -1.8),
                            (HeadY, -1.0),
                        ],
                    ),
                    ClipKey::new(
                        0.6,
                        &[
                            (EarL, -0.35),
                            (EarR, -0.35),
                            (EyeOpen, 0.25),
                            (BodyLift, -1.2),
                            (HeadY, -0.6),
                        ],
                    ),
                    ClipKey::new(1.0, &[]),
                ],
            )
        }),
    )
    .with_priority(Priority::AMBIENT)
});

impl Gesture {
    /// The charger goes in: ears up, eyes wide, a small lift.
    pub fn perk_up() -> Gesture {
        PERK_UP.clone()
    }
}
