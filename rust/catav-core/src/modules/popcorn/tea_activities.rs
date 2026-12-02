//! `Modules/Popcorn/TeaActivities.swift`.

use crate::animation::clips::{
    Clip, ClipKey, ClipMarker, ClipSpec, PoseChannel, PoseChannel::*, merging,
};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static SIP_TEA: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "sipTea",
        0.0,
        0.0,
        ClipSpec::new("sipTea", false, |a| {
            let reach: &[(PoseChannel, f64)] = &[
                (PawLWeight, 1.0),
                (HeadX, -1.2),
                (GazeX, -0.6),
                (GazeY, 0.4),
            ];
            let lifted: &[(PoseChannel, f64)] = &[
                (PawLWeight, 1.0),
                (HeadX, -0.5),
                (HeadY, 1.6),
                (HeadTilt, -0.04),
            ];
            let sip: &[(PoseChannel, f64)] = &[
                (PawLWeight, 1.0),
                (HeadX, -0.6),
                (HeadY, 2.4),
                (HeadTilt, -0.05),
                (EyeOpen, -0.9),
                (MouthOpen, 0.15),
            ];
            // The paw settles at the grip before taking the mug and after setting it down (its
            // spring has caught up by then), so the mug never jumps between the desk and the paw.
            Clip::new(
                2.1,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.32, reach).paw_l(a.paw_l(53.0, 98.0)),
                    ClipKey::new(0.6, reach).paw_l(a.paw_l(53.0, 98.0)),
                    // The held mug sits 8 left of and 8 above the paw, so these put its rim at the
                    // mouth.
                    ClipKey::new(1.0, lifted).paw_l(a.mouth(98.0, 88.0)),
                    ClipKey::new(1.15, sip).paw_l(a.mouth(101.0, 85.0)),
                    ClipKey::new(1.35, &merging(sip, &[(MouthOpen, 0.0), (EyeSmile, 0.3)]))
                        .paw_l(a.mouth(101.0, 85.0)),
                    ClipKey::new(1.62, reach).paw_l(a.paw_l(53.0, 98.0)),
                    ClipKey::new(1.9, &merging(reach, &[(EyeSmile, 0.3)]))
                        .paw_l(a.paw_l(53.0, 98.0)),
                    ClipKey::new(2.1, &[]),
                ],
            )
            .with_markers(vec![
                ClipMarker::new("grab", 0.58),
                ClipMarker::new("eat", 1.15),
                ClipMarker::new("down", 1.88),
            ])
        }),
    )
    .with_wakes(false)
});

static REFILL_TEA: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new("refillTea", 0.0, 0.0, Activity::refill_clip("refillTea")).with_wakes(false)
});

impl Activity {
    /// A sip of tea: the left paw takes the mug ("grab"), lifts it to the mouth, a sip with eyes
    /// closed ("eat"), and sets it back down ("down"). The mug itself is drawn by `TeaMug`.
    pub fn sip_tea() -> Activity {
        SIP_TEA.clone()
    }

    /// The mug dips behind the keyboard and comes back full (the same quick peek as popcorn's
    /// refill).
    pub fn refill_tea() -> Activity {
        REFILL_TEA.clone()
    }
}
