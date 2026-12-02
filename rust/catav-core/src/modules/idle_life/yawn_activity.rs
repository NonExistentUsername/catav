//! `Modules/IdleLife/YawnActivity.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel, PoseChannel::*};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static YAWN: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "yawn",
        1.0,
        3.0,
        ClipSpec::new("yawn", false, |_| {
            let wide: &[(PoseChannel, f64)] = &[
                (MouthOpen, 1.0),
                (EyeOpen, -0.95),
                (EyeSmile, 0.4),
                (HeadY, -4.0),
                (EarL, 0.45),
                (EarR, 0.45),
                (Whiskers, 0.45),
            ];
            Clip::new(
                2.5,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.7,
                        &[
                            (MouthOpen, 0.6),
                            (EyeOpen, -0.8),
                            (EyeSmile, 0.25),
                            (HeadY, -2.5),
                            (EarL, 0.3),
                            (EarR, 0.3),
                            (Whiskers, 0.3),
                        ],
                    ),
                    ClipKey::new(1.0, wide),
                    ClipKey::new(1.6, wide),
                    ClipKey::new(1.85, &[(MouthOpen, 0.0), (EyeOpen, -0.5), (HeadY, -1.0)]),
                    ClipKey::new(1.95, &[(Tongue, 1.0), (EyeOpen, -0.4)]),
                    ClipKey::new(2.25, &[(Tongue, 0.0), (EyeOpen, -0.2)]),
                    ClipKey::new(2.35, &[(HeadX, 0.8)]),
                    ClipKey::new(2.42, &[(HeadX, -0.8)]),
                    ClipKey::new(2.5, &[]),
                ],
            )
        }),
    )
});

impl Activity {
    /// A wide yawn; likelier when drowsy or at bedtime.
    pub fn yawn() -> Activity {
        YAWN.clone()
    }
}
