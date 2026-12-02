//! `Behavior/Activities/WaveActivity.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static WAVE: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "wave",
        0.0,
        0.0,
        ClipSpec::new("wave", false, |a| {
            let (hi, lo) = (a.eye_r(139.0, 66.0), a.eye_r(134.0, 73.0));
            Clip::new(
                2.2,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.35,
                        &[
                            (PawRWeight, 1.0),
                            (EyeOpen, 0.1),
                            (HeadTilt, 0.08),
                            (EarR, -0.1),
                        ],
                    )
                    .paw_r(hi),
                    ClipKey::new(0.6, &[(PawRWeight, 1.0), (EyeOpen, 0.1), (HeadTilt, 0.06)])
                        .paw_r(lo),
                    ClipKey::new(0.85, &[(PawRWeight, 1.0), (EyeOpen, 0.1), (HeadTilt, 0.08)])
                        .paw_r(hi),
                    ClipKey::new(1.1, &[(PawRWeight, 1.0), (EyeOpen, 0.1), (HeadTilt, 0.06)])
                        .paw_r(lo),
                    ClipKey::new(1.35, &[(PawRWeight, 1.0), (EyeOpen, 0.1), (HeadTilt, 0.08)])
                        .paw_r(hi),
                    ClipKey::new(1.8, &[(PawRWeight, 1.0), (HeadTilt, 0.04)])
                        .paw_r(a.eye_r(128.0, 78.0)),
                    ClipKey::new(2.2, &[]),
                ],
            )
        }),
    )
    .with_wakes(false)
});

impl Activity {
    /// Waves hello (onboarding). Only on request, and it doesn't wake the cat.
    pub fn wave() -> Activity {
        WAVE.clone()
    }
}
