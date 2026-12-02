//! `Modules/WelcomeBack/WelcomeBackGesture.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::priority::Priority;
use std::sync::LazyLock;

static WELCOME_BACK: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "welcomeBack",
        ClipSpec::new("welcomeBack", false, |_| {
            Clip::new(
                1.6,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.15,
                        &[
                            (EarL, -0.4),
                            (EarR, -0.4),
                            (EyeOpen, 0.25),
                            (Pupil, 0.25),
                            (GazeY, -0.4),
                        ],
                    ),
                    ClipKey::new(
                        0.32,
                        &[
                            (EarL, -0.4),
                            (EarR, -0.4),
                            (EyeOpen, 0.25),
                            (Pupil, 0.25),
                            (BodyLift, -3.0),
                            (HeadY, -1.5),
                            (GazeY, -0.4),
                        ],
                    ),
                    ClipKey::new(
                        0.55,
                        &[
                            (EarL, -0.35),
                            (EarR, -0.35),
                            (EyeOpen, 0.2),
                            (BodyLift, 0.6),
                            (GazeY, -0.4),
                        ],
                    ),
                    ClipKey::new(0.75, &[(EarL, -0.3), (EarR, -0.3), (GazeY, -0.4)]),
                    ClipKey::new(
                        1.0,
                        &[
                            (EarL, -0.25),
                            (EarR, -0.25),
                            (EyeOpen, -0.9),
                            (EyeSmile, 0.5),
                            (GazeY, -0.4),
                        ],
                    ),
                    ClipKey::new(
                        1.3,
                        &[
                            (EarL, -0.2),
                            (EarR, -0.2),
                            (EyeOpen, -0.6),
                            (EyeSmile, 0.45),
                        ],
                    ),
                    ClipKey::new(1.6, &[]),
                ],
            )
        }),
    )
    .with_priority(Priority::ATTENTION)
});

impl Gesture {
    /// Happy to see you: ears up, eyes bright, a small hop, then a slow blink.
    pub fn welcome_back() -> Gesture {
        WELCOME_BACK.clone()
    }
}
