//! `Modules/IdleLife/EarTwitchActivity.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static EAR_TWITCH: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "earTwitch",
        3.0,
        3.0,
        ClipSpec::new("earTwitch", true, |_| {
            Clip::new(
                0.5,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.07, &[(EarL, 0.45)]),
                    ClipKey::new(0.18, &[(EarL, -0.12)]),
                    ClipKey::new(0.32, &[(EarL, 0.1)]),
                    ClipKey::new(0.5, &[]),
                ],
            )
        }),
    )
});

impl Activity {
    /// One ear flicks.
    pub fn ear_twitch() -> Activity {
        EAR_TWITCH.clone()
    }
}
