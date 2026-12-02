//! `Modules/Reactions/ShortcutGestures.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::gesture::Gesture;
use std::sync::LazyLock;

static PICK_UP_CHIP: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "pickUpChip",
        ClipSpec::new("pickUpChip", false, |a| {
            Clip::new(
                0.7,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.15, &[(PawLWeight, 1.0), (HeadY, 1.0), (GazeY, 0.5)])
                        .paw_l(a.paw_l(92.0, 104.0)),
                    ClipKey::new(
                        0.4,
                        &[
                            (PawLWeight, 1.0),
                            (HeadY, 0.5),
                            (GazeY, 0.3),
                            (EyeSmile, 0.2),
                        ],
                    )
                    .paw_l(a.paw_l(94.0, 98.0)),
                    ClipKey::new(0.7, &[]),
                ],
            )
        }),
    )
});

static PAT_CHIP: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "patChip",
        ClipSpec::new("patChip", false, |a| {
            Clip::new(
                0.6,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.15, &[(PawLWeight, 1.0), (GazeY, 0.6)])
                        .paw_l(a.paw_l(96.0, 101.0)),
                    ClipKey::new(0.3, &[(PawLWeight, 1.0), (BodyLift, 0.6), (GazeY, 0.7)])
                        .paw_l(a.paw_l(97.0, 110.5)),
                    ClipKey::new(0.45, &[(PawLWeight, 1.0), (GazeY, 0.5), (EyeSmile, 0.25)])
                        .paw_l(a.paw_l(97.0, 110.5)),
                    ClipKey::new(0.6, &[]),
                ],
            )
        }),
    )
});

static SMALL_PAT: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "smallPat",
        ClipSpec::new("smallPat", false, |a| {
            Clip::new(
                0.4,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.12, &[(PawLWeight, 1.0)]).paw_l(a.paw_l(93.0, 106.0)),
                    ClipKey::new(0.24, &[(PawLWeight, 1.0), (BodyLift, 0.3)])
                        .paw_l(a.paw_l(94.0, 110.5)),
                    ClipKey::new(0.4, &[]),
                ],
            )
        }),
    )
});

static SAVE_STAMP: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "saveStamp",
        ClipSpec::new("saveStamp", false, |a| {
            Clip::new(
                0.8,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.2,
                        &[(PawRWeight, 1.0), (HeadY, -0.5), (ShoulderLift, 1.0)],
                    )
                    .paw_r(a.paw_r(108.0, 99.0)),
                    ClipKey::new(0.36, &[(PawRWeight, 1.0), (BodyLift, 1.2), (HeadY, 1.0)])
                        .paw_r(a.paw_r(106.0, 113.0)),
                    ClipKey::new(
                        0.5,
                        &[
                            (PawRWeight, 1.0),
                            (BodyLift, 0.4),
                            (EyeOpen, -0.85),
                            (EyeSmile, 0.35),
                        ],
                    )
                    .paw_r(a.paw_r(106.0, 112.0)),
                    ClipKey::new(0.68, &[(EyeOpen, -0.5), (EyeSmile, 0.3)]),
                    ClipKey::new(0.8, &[]),
                ],
            )
        }),
    )
});

static LEAN_ON_KEY: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "leanOnKey",
        ClipSpec::new("leanOnKey", false, |_| {
            Clip::new(
                1.4,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.25,
                        &[
                            (ShoulderLift, -1.5),
                            (BodyLean, 1.2),
                            (HeadTilt, 0.08),
                            (GazeY, -0.45),
                        ],
                    ),
                    ClipKey::new(
                        0.5,
                        &[
                            (ShoulderLift, -1.8),
                            (BodyLean, 1.5),
                            (HeadTilt, 0.1),
                            (GazeY, -0.5),
                        ],
                    ),
                    ClipKey::new(
                        0.75,
                        &[
                            (ShoulderLift, -1.4),
                            (BodyLean, 1.1),
                            (HeadTilt, 0.07),
                            (GazeY, -0.5),
                        ],
                    ),
                    ClipKey::new(
                        1.0,
                        &[
                            (ShoulderLift, -1.7),
                            (BodyLean, 1.4),
                            (HeadTilt, 0.1),
                            (GazeY, -0.5),
                            (EarL, -0.15),
                        ],
                    ),
                    ClipKey::new(1.4, &[]),
                ],
            )
        }),
    )
});

static CAPS_SHOUT: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "capsShout",
        ClipSpec::new("capsShout", false, |_| {
            Clip::new(
                0.9,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.1,
                        &[
                            (EarL, 0.7),
                            (EarR, 0.7),
                            (EyeOpen, 0.35),
                            (Pupil, -0.25),
                            (BodyLift, -1.5),
                            (Whiskers, 0.4),
                        ],
                    ),
                    ClipKey::new(
                        0.6,
                        &[
                            (EarL, 0.65),
                            (EarR, 0.65),
                            (EyeOpen, 0.3),
                            (Pupil, -0.2),
                            (BodyLift, -1.2),
                            (Whiskers, 0.35),
                        ],
                    ),
                    ClipKey::new(0.9, &[]),
                ],
            )
        }),
    )
});

impl Gesture {
    /// The left paw lifts a small glowing chip off the keys up to the chest.
    pub fn pick_up_chip() -> Gesture {
        PICK_UP_CHIP.clone()
    }

    /// The chip patted down onto the keyboard's middle.
    pub fn pat_chip() -> Gesture {
        PAT_CHIP.clone()
    }

    /// ⌘V with nothing held: a small pat.
    pub fn small_pat() -> Gesture {
        SMALL_PAT.clone()
    }

    /// ⌘S: a firm right-paw stamp on the front edge, then a satisfied slow blink.
    pub fn save_stamp() -> Gesture {
        SAVE_STAMP.clone()
    }

    /// A key held down: the cat leans into it, tilts its head and looks at the person.
    pub fn lean_on_key() -> Gesture {
        LEAN_ON_KEY.clone()
    }

    /// Caps Lock shouting: ears back, eyes wide, a little lean back.
    pub fn caps_shout() -> Gesture {
        CAPS_SHOUT.clone()
    }
}
