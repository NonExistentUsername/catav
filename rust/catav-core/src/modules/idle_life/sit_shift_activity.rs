//! `Modules/IdleLife/SitShiftActivity.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static SIT_SHIFT: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "sitShift",
        2.0,
        2.0,
        ClipSpec::new("sitShift", true, |_| {
            Clip::new(
                1.6,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.4, &[(BodyLean, -3.0), (BodyLift, 1.0)]),
                    ClipKey::new(0.9, &[(BodyLean, 2.0), (BodyLift, -0.5)]),
                    ClipKey::new(1.6, &[]),
                ],
            )
        }),
    )
});

impl Activity {
    /// Shifts its weight from side to side.
    pub fn sit_shift() -> Activity {
        SIT_SHIFT.clone()
    }
}
