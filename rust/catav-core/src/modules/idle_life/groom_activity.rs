//! `Modules/IdleLife/GroomActivity.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel, PoseChannel::*};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static GROOM: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "groom",
        2.0,
        2.0,
        ClipSpec::new("groom", false, |a| {
            let (mouth_paw, lick) = (a.mouth(104.0, 85.0), a.mouth(104.0, 83.5));
            let lap: &[(PoseChannel, f64)] = &[
                (PawRWeight, 1.0),
                (HeadTilt, 0.14),
                (HeadY, 4.0),
                (EyeOpen, -0.9),
                (Tongue, 1.0),
            ];
            let rest: &[(PoseChannel, f64)] = &[
                (PawRWeight, 1.0),
                (HeadTilt, 0.1),
                (HeadY, 2.5),
                (EyeOpen, -0.9),
            ];
            let wash: &[(PoseChannel, f64)] = &[
                (PawRWeight, 1.0),
                (HeadTilt, 0.26),
                (HeadY, 5.0),
                (EarR, 0.45),
                (EyeOpen, -0.9),
            ];
            Clip::new(
                4.6,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.2, &[(HeadY, -1.0)]),
                    ClipKey::new(
                        0.65,
                        &[
                            (PawRWeight, 1.0),
                            (HeadTilt, 0.12),
                            (HeadY, 3.0),
                            (EyeOpen, -0.85),
                        ],
                    )
                    .paw_r(mouth_paw),
                    ClipKey::new(0.95, lap).paw_r(lick),
                    ClipKey::new(1.2, rest).paw_r(mouth_paw),
                    ClipKey::new(1.5, lap).paw_r(lick),
                    ClipKey::new(1.75, rest).paw_r(mouth_paw),
                    ClipKey::new(2.05, lap).paw_r(lick),
                    ClipKey::new(2.35, rest).paw_r(mouth_paw),
                    ClipKey::new(2.75, wash).paw_r(a.mouth(113.0, 79.0)),
                    ClipKey::new(3.05, wash).paw_r(a.mouth(119.0, 70.0)),
                    ClipKey::new(3.35, wash).paw_r(a.mouth(121.0, 63.0)),
                    ClipKey::new(
                        3.75,
                        &[
                            (PawRWeight, 1.0),
                            (HeadTilt, 0.1),
                            (HeadY, 2.0),
                            (EyeOpen, -0.5),
                        ],
                    )
                    .paw_r(a.mouth(112.0, 86.0)),
                    ClipKey::new(4.6, &[]),
                ],
            )
        }),
    )
});

impl Activity {
    /// Licks a paw and washes over one ear.
    pub fn groom() -> Activity {
        GROOM.clone()
    }
}
