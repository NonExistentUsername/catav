//! `Modules/IdleLife/LookAroundActivity.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static LOOK_AROUND: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "lookAround",
        3.0,
        3.0,
        ClipSpec::new("lookAround", true, |_| {
            Clip::new(
                2.6,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.35, &[(GazeX, -1.0), (HeadTilt, -0.09), (HeadX, -2.0)]),
                    ClipKey::new(1.0, &[(GazeX, -1.0), (HeadTilt, -0.09), (HeadX, -2.0)]),
                    ClipKey::new(
                        1.45,
                        &[(GazeX, 1.0), (GazeY, -0.35), (HeadTilt, 0.08), (HeadX, 2.0)],
                    ),
                    ClipKey::new(
                        2.05,
                        &[(GazeX, 1.0), (GazeY, -0.35), (HeadTilt, 0.08), (HeadX, 2.0)],
                    ),
                    ClipKey::new(2.6, &[]),
                ],
            )
        }),
    )
});

impl Activity {
    /// Glances one way, then the other.
    pub fn look_around() -> Activity {
        LOOK_AROUND.clone()
    }
}
