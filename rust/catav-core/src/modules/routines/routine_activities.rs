//! `Modules/Routines/RoutineActivities.swift`: the routines' clips. Weight 0: only the routine
//! mood plays them.

use crate::animation::clips::{
    Clip, ClipKey, ClipMarker, ClipSpec, PoseChannel, PoseChannel::*, merging_keeping,
};
use crate::behavior::activity::Activity;
use crate::geom::Point;
use std::sync::LazyLock;

static EAT_MEAL: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "eatMeal",
        0.0,
        0.0,
        ClipSpec::new("eatMeal", false, |a| {
            let (wide_l, wide_r) = (a.paw_l(80.0, 110.5), a.paw_r(120.0, 110.5));
            let paws: &[(PoseChannel, f64)] = &[(PawLWeight, 1.0), (PawRWeight, 1.0)];
            let with = |v: &[(PoseChannel, f64)]| merging_keeping(v, paws);
            let look = with(&[(GazeY, 0.85), (HeadY, 3.0), (EarL, -0.15), (EarR, -0.15)]);
            let down = with(&[
                (HeadY, 27.0),
                (EyeOpen, -0.9),
                (EarL, 0.05),
                (EarR, 0.05),
                (HeadTilt, 0.03),
            ]);
            let bite = with(&[
                (HeadY, 28.2),
                (EyeOpen, -0.9),
                (MouthOpen, 0.3),
                (EarL, 0.08),
                (EarR, 0.08),
                (HeadTilt, -0.02),
            ]);
            let chew = with(&[
                (HeadY, 12.0),
                (EyeOpen, -0.35),
                (MouthOpen, 0.12),
                (GazeY, 0.2),
            ]);
            let chew_shut = with(&[(HeadY, 12.4), (EyeOpen, -0.4)]);
            let glance = with(&[(HeadY, 11.0), (EyeOpen, 0.0), (GazeY, -0.1)]);
            let key =
                |t: f64, v: &[(PoseChannel, f64)]| ClipKey::new(t, v).paw_l(wide_l).paw_r(wide_r);
            let mut keys = vec![
                ClipKey::new(0.0, &[]),
                ClipKey::new(
                    0.6,
                    &[(GazeY, 0.85), (HeadY, 3.0), (EarL, -0.15), (EarR, -0.15)],
                ),
                key(1.5, &look),
            ];
            let munch = |keys: &mut Vec<ClipKey>, t0: f64, t1: f64| {
                keys.push(key(t0, &down));
                let (mut t, mut k) = (t0 + 0.2, 0);
                while t < t1 {
                    keys.push(key(t, if k % 2 == 0 { &bite } else { &down }));
                    t += 0.19;
                    k += 1;
                }
            };
            let pause = |keys: &mut Vec<ClipKey>, t0: f64| {
                keys.push(key(t0, &chew));
                keys.push(key(t0 + 0.45, &chew_shut));
                keys.push(key(t0 + 0.9, &chew));
                keys.push(key(t0 + 1.4, &glance));
                keys.push(key(t0 + 2.2, &glance));
            };
            munch(&mut keys, 2.4, 9.4);
            pause(&mut keys, 9.8);
            munch(&mut keys, 12.4, 19.2);
            pause(&mut keys, 19.6);
            munch(&mut keys, 22.2, 26.8);
            let lick = with(&[
                (HeadY, 4.0),
                (Tongue, 1.0),
                (EyeSmile, 0.3),
                (EyeOpen, -0.3),
            ]);
            let lips = with(&[(HeadY, 4.0), (EyeSmile, 0.3), (EyeOpen, -0.3)]);
            keys.extend([
                key(27.2, &lips),
                key(27.6, &lick),
                key(27.95, &lips),
                key(28.3, &lick),
                key(28.7, &lips),
                ClipKey::new(29.3, &[(EyeSmile, 0.2)]),
                ClipKey::new(30.0, &[]),
            ]);
            Clip::new(30.0, keys)
        }),
    )
});

static WASH: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "wash",
        0.0,
        0.0,
        ClipSpec::new("wash", false, |a| {
            let mut keys = vec![ClipKey::new(0.0, &[])];
            let side = |keys: &mut Vec<ClipKey>, right: bool, t0: f64| {
                let s: f64 = if right { 1.0 } else { -1.0 };
                let paw = if right { PawRWeight } else { PawLWeight };
                let ear = if right { EarR } else { EarL };
                let at = |x: f64, y: f64| -> Point { a.mouth(100.0 + (x - 100.0) * s, y) };
                let lap: &[(PoseChannel, f64)] = &[
                    (paw, 1.0),
                    (HeadTilt, 0.14 * s),
                    (HeadY, 4.0),
                    (EyeOpen, -0.9),
                    (Tongue, 1.0),
                ];
                let rest: &[(PoseChannel, f64)] = &[
                    (paw, 1.0),
                    (HeadTilt, 0.1 * s),
                    (HeadY, 2.5),
                    (EyeOpen, -0.9),
                ];
                let wipe: &[(PoseChannel, f64)] = &[
                    (paw, 1.0),
                    (HeadTilt, 0.26 * s),
                    (HeadY, 5.0),
                    (ear, 0.45),
                    (EyeOpen, -0.9),
                ];
                let mut key = |t: f64, v: &[(PoseChannel, f64)], p: Point| {
                    let k = ClipKey::new(t0 + t, v);
                    keys.push(if right { k.paw_r(p) } else { k.paw_l(p) });
                };
                key(
                    0.45,
                    &[
                        (paw, 1.0),
                        (HeadTilt, 0.12 * s),
                        (HeadY, 3.0),
                        (EyeOpen, -0.85),
                    ],
                    at(104.0, 85.0),
                );
                for k in 0..3 {
                    key(0.75 + k as f64 * 0.55, lap, at(104.0, 83.5));
                    key(1.0 + k as f64 * 0.55, rest, at(104.0, 85.0));
                }
                for round in 0..2 {
                    let r = 2.5 + round as f64 * 1.0;
                    key(r, wipe, at(113.0, 79.0));
                    key(r + 0.3, wipe, at(119.0, 70.0));
                    key(r + 0.6, wipe, at(121.0, 63.0));
                }
                key(
                    4.7,
                    &[
                        (paw, 1.0),
                        (HeadTilt, 0.08 * s),
                        (HeadY, 2.0),
                        (EyeOpen, -0.6),
                    ],
                    at(110.0, 86.0),
                );
            };
            side(&mut keys, true, 0.0);
            side(&mut keys, true, 4.8);
            keys.push(ClipKey::new(9.8, &[]));
            side(&mut keys, false, 10.0);
            side(&mut keys, false, 14.8);
            let chest: &[(PoseChannel, f64)] = &[
                (HeadY, 9.0),
                (HeadTilt, 0.12),
                (EyeOpen, -0.95),
                (HeadX, 1.5),
            ];
            let chest_lick: &[(PoseChannel, f64)] = &[
                (HeadY, 10.0),
                (HeadTilt, 0.1),
                (EyeOpen, -0.95),
                (HeadX, 1.2),
                (Tongue, 1.0),
            ];
            keys.extend([
                ClipKey::new(19.8, &[]),
                ClipKey::new(20.3, chest),
                ClipKey::new(20.6, chest_lick),
                ClipKey::new(20.9, chest),
                ClipKey::new(21.2, chest_lick),
                ClipKey::new(21.5, chest),
                ClipKey::new(21.8, chest_lick),
                ClipKey::new(22.2, &[(EyeOpen, -0.2)]),
                ClipKey::new(22.6, &[(EyeOpen, -0.95), (EyeSmile, 0.6)]),
                ClipKey::new(23.4, &[(EyeOpen, -0.6), (EyeSmile, 0.6)]),
                ClipKey::new(24.0, &[]),
            ]);
            Clip::new(24.0, keys)
        }),
    )
});

static BAT_PAPER_CLIP: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "batPaperClip",
        0.0,
        0.0,
        ClipSpec::new("batPaperClip", false, |a| {
            let notice: &[(PoseChannel, f64)] = &[
                (GazeX, 0.7),
                (GazeY, 0.75),
                (HeadTilt, 0.06),
                (HeadY, 2.0),
                (EarL, -0.25),
                (EarR, -0.25),
            ];
            let look: &[(PoseChannel, f64)] = &[
                (GazeX, 0.0),
                (GazeY, -0.45),
                (HeadTilt, 0.04),
                (EarL, -0.2),
                (EarR, -0.2),
            ];
            let bat = |t0: f64, p: Point| -> [ClipKey; 3] {
                [
                    ClipKey::new(t0, &[(PawRWeight, 1.0), (GazeY, 0.6)])
                        .paw_r(a.paw_r(118.0, 104.0)),
                    ClipKey::new(
                        t0 + 0.18,
                        &[(PawRWeight, 1.0), (GazeY, 0.7), (BodyLift, 0.4)],
                    )
                    .paw_r(p),
                    ClipKey::new(t0 + 0.45, &[(PawRWeight, 1.0), (GazeY, -0.3)])
                        .paw_r(a.paw_r(117.0, 106.0)),
                ]
            };
            let mut keys = vec![
                ClipKey::new(0.0, &[]),
                ClipKey::new(0.8, notice),
                ClipKey::new(2.4, notice),
            ];
            keys.extend(bat(2.8, a.paw_r(121.0, 108.5)));
            keys.extend([ClipKey::new(3.6, look), ClipKey::new(5.4, look)]);
            keys.extend(bat(5.8, a.paw_r(121.0, 108.5)));
            keys.extend([ClipKey::new(6.6, look), ClipKey::new(9.2, look)]);
            keys.extend([
                ClipKey::new(9.6, &[(PawRWeight, 1.0), (GazeY, 0.7), (GazeX, 0.6)])
                    .paw_r(a.paw_r(118.0, 106.0)),
                ClipKey::new(
                    10.1,
                    &[
                        (PawRWeight, 1.0),
                        (GazeY, 0.75),
                        (GazeX, 0.7),
                        (BodyLean, 0.8),
                    ],
                )
                .paw_r(a.paw_r(127.0, 108.5)),
                ClipKey::new(10.6, &[(GazeY, 0.9), (GazeX, 0.7), (HeadTilt, 0.1)]),
                ClipKey::new(11.4, &[(GazeY, 0.9), (GazeX, 0.7), (HeadTilt, 0.1)]),
                ClipKey::new(12.2, &[(GazeY, -0.45), (EyeSmile, 0.45), (EyeOpen, -0.25)]),
                ClipKey::new(13.4, &[(GazeY, -0.4), (EyeSmile, 0.4), (EyeOpen, -0.2)]),
                ClipKey::new(14.0, &[]),
            ]);
            Clip::new(14.0, keys)
        }),
    )
});

static LITTER_TRIP: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "litterTrip",
        0.0,
        0.0,
        ClipSpec::new("litterTrip", false, |_| {
            let alert: &[(PoseChannel, f64)] = &[(EarL, -0.2), (EarR, -0.2), (EyeOpen, 0.1)];
            let proud: &[(PoseChannel, f64)] = &[
                (EyeSmile, 0.55),
                (EyeOpen, -0.2),
                (HeadY, -1.2),
                (HeadTilt, 0.06),
                (EarL, -0.25),
                (EarR, -0.25),
            ];
            Clip::new(
                16.0,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.4,
                        &merging_keeping(alert, &[(GazeX, -0.8), (HeadX, -2.0)]),
                    ),
                    ClipKey::new(0.9, &merging_keeping(alert, &[(GazeX, 0.8), (HeadX, 2.0)])),
                    ClipKey::new(1.25, alert),
                    // a little spring up …
                    ClipKey::new(
                        1.45,
                        &[(BodyLift, -2.5), (HeadY, -2.0), (EarL, -0.2), (EarR, -0.2)],
                    ),
                    // … and down out of sight
                    ClipKey::new(2.0, &[(Duck, 1.0), (EarL, 0.1), (EarR, 0.1)]),
                    ClipKey::new(3.3, &[(Duck, 1.0)]),
                    // ear tips peek
                    ClipKey::new(3.7, &[(Duck, 0.8), (EarL, -0.25), (EarR, -0.25)]),
                    ClipKey::new(4.3, &[(Duck, 0.8), (EarL, -0.25), (EarR, -0.25)]),
                    ClipKey::new(4.7, &[(Duck, 1.0)]),
                    ClipKey::new(10.9, &[(Duck, 1.0)]),
                    // pops back up
                    ClipKey::new(11.45, &merging_keeping(proud, &[(Duck, 0.0)])),
                    ClipKey::new(11.7, &merging_keeping(proud, &[(BodyLift, -1.5)])),
                    ClipKey::new(12.0, proud),
                    ClipKey::new(15.0, proud),
                    ClipKey::new(16.0, &[]),
                ],
            )
            .with_markers(vec![ClipMarker::new("scratch", 5.0)])
        }),
    )
});

impl Activity {
    /// A meal: looks down at the bowl, sets its paws wide, lowers its head into the bowl and
    /// munches, pausing to chew and glance up twice, then licks its lips. About 30 s.
    pub fn eat_meal() -> Activity {
        EAT_MEAL.clone()
    }

    /// A thorough wash: licks the right paw and wipes over the face and ear (twice), the same on
    /// the left, licks its chest, then a contented slow blink. About 24 s.
    pub fn wash() -> Activity {
        WASH.clone()
    }

    /// A paper clip on the keyboard's edge: the cat notices it, bats it twice while looking at the
    /// person, then nudges it off the edge and watches it go. About 14 s.
    pub fn bat_paper_clip() -> Activity {
        BAT_PAPER_CLIP.clone()
    }

    /// A trip to the litter box: glances left and right, hops down behind the keyboard (the ear
    /// tips peek once), scratches out of sight (the litter puffs), then pops back up looking proud.
    /// About 16 s.
    pub fn litter_trip() -> Activity {
        LITTER_TRIP.clone()
    }
}
