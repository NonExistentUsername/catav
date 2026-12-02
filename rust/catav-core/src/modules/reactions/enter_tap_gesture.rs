//! `Modules/Reactions/EnterTapGesture.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::gesture::Gesture;
use std::sync::LazyLock;

static ENTER_TAP: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "enterTap",
        ClipSpec::new("enterTap", false, |_| {
            Clip::new(
                0.32,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.07,
                        &[(BodyLift, 1.8), (HeadY, 1.2), (EarL, -0.1), (EarR, -0.1)],
                    ),
                    ClipKey::new(0.32, &[]),
                ],
            )
        }),
    )
});

impl Gesture {
    /// A small nod as the Return key goes down.
    pub fn enter_tap() -> Gesture {
        ENTER_TAP.clone()
    }
}
