//! `Modules/IdleLife/SlowBlinkActivity.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static SLOW_BLINK: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "slowBlink",
        2.0,
        2.0,
        ClipSpec::new("slowBlink", false, |_| {
            Clip::new(
                1.8,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.6,
                        &[
                            (EyeOpen, -0.94),
                            (EyeSmile, 0.45),
                            (HeadTilt, 0.05),
                            (EarL, 0.08),
                            (EarR, 0.08),
                        ],
                    ),
                    ClipKey::new(
                        1.0,
                        &[
                            (EyeOpen, -0.94),
                            (EyeSmile, 0.45),
                            (HeadTilt, 0.05),
                            (EarL, 0.08),
                            (EarR, 0.08),
                        ],
                    ),
                    ClipKey::new(1.8, &[]),
                ],
            )
        }),
    )
});

impl Activity {
    /// A slow, contented blink.
    pub fn slow_blink() -> Activity {
        SLOW_BLINK.clone()
    }
}
