//! `Animation/Pose.swift`.

use super::layers::props_layer::PropPose;
use crate::behavior::paw_planner::Paw;
use crate::geom::{Point, Vector, lerp};
use crate::layout::CatLayout;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PawPose {
    /// Paw center (canvas units). Already solved by IK, so always reachable from `shoulder`.
    pub target: Point,
    pub shoulder: Point,
    /// The elbow from two-bone IK (shoulder, elbow, wrist).
    pub elbow: Point,
    /// 0...1, how hard the paw is pressing (renderer squashes the paw).
    pub press: f64,
}

impl PawPose {
    /// Swift's initializer with `press: 0` defaulted.
    pub fn new(target: Point, shoulder: Point, elbow: Point) -> PawPose {
        PawPose {
            target,
            shoulder,
            elbow,
            press: 0.0,
        }
    }
}

/// Everything the renderer needs to draw one frame of the cat. Canvas units and radians.
#[derive(Clone, PartialEq, Debug)]
pub struct Pose {
    pub body_lean: f64,
    pub body_lift: f64,
    /// 0 = sitting tall, 1 = fully curled/squashed.
    pub body_squash: f64,
    /// Breathing phase scaled by amplitude, roughly -1...1.
    pub breath: f64,

    pub head_offset: Vector,
    pub head_tilt: f64,
    /// Positive = ear rotates outward/back (relaxed, flattened); negative = forward/alert.
    pub ear_l: f64,
    pub ear_r: f64,
    /// 0 closed ... 1 open ... 1.25 wide.
    pub eye_open: f64,
    /// 0 slit ... 1 round.
    pub pupil: f64,
    /// -1...1 per axis, where the pupils look.
    pub gaze: Vector,
    pub mouth_open: f64,
    pub tongue: f64,
    /// Positive = whiskers pulled back.
    pub whiskers: f64,
    /// Upper-lid tilt: positive drops the outer corners (sleepy), negative raises them (focused).
    pub lid_tilt: f64,
    /// Lower lids rising into a content "^ ^" squint, 0...1.
    pub eye_smile: f64,
    /// Paw size multiplier (cover-eyes, big stretch toward the viewer).
    pub paw_scale: f64,

    pub paw_l: PawPose,
    pub paw_r: PawPose,
    pub shoulder_lift: f64,

    pub tail_base: f64,
    pub tail_curl: f64,
    pub tail_angles: Vec<f64>,

    /// 0...1: tail root tucked against the hip (sleep), so the tail reads as attached.
    pub tail_tuck: f64,

    pub zzz: bool,
    /// Objects beside the cat this frame (see `PropsLayer`).
    pub props: Vec<PropPose>,
    pub cover_eyes: f64,
    /// 0...1: the cat ducks down behind the keyboard (1 = out of sight).
    pub duck: f64,
}

/// One scalar channel of a `Pose` (Swift's `WritableKeyPath<Pose, CGFloat>`).
#[derive(Clone, Copy)]
pub struct ScalarChannel {
    pub get: fn(&Pose) -> f64,
    pub set: fn(&mut Pose, f64),
}

macro_rules! scalar_channels {
    ($($($f:ident).+),+ $(,)?) => {
        [$(ScalarChannel { get: |p| p.$($f).+, set: |p, v| p.$($f).+ = v }),+]
    };
}

impl Pose {
    pub fn new(layout: &CatLayout) -> Pose {
        Pose {
            body_lean: 0.0,
            body_lift: 0.0,
            body_squash: 0.0,
            breath: 0.0,
            head_offset: Vector::ZERO,
            head_tilt: 0.0,
            ear_l: 0.0,
            ear_r: 0.0,
            eye_open: 1.0,
            pupil: 0.35,
            gaze: Vector::ZERO,
            mouth_open: 0.0,
            tongue: 0.0,
            whiskers: 0.0,
            lid_tilt: 0.0,
            eye_smile: 0.0,
            paw_scale: 1.0,
            paw_l: PawPose::new(layout.rest_paw_l, layout.shoulder_l, layout.shoulder_l),
            paw_r: PawPose::new(layout.rest_paw_r, layout.shoulder_r, layout.shoulder_r),
            shoulder_lift: 0.0,
            tail_base: 0.05,
            tail_curl: -3.0,
            tail_angles: vec![],
            tail_tuck: 0.0,
            zzz: false,
            props: vec![],
            cover_eyes: 0.0,
            duck: 0.0,
        }
    }

    /// `Pose.sitting`.
    pub fn sitting() -> Pose {
        Pose::new(&CatLayout::standard())
    }

    pub fn paw(&self, p: Paw) -> PawPose {
        if p == Paw::Left {
            self.paw_l
        } else {
            self.paw_r
        }
    }

    /// Scalar channels that blend linearly.
    pub const SCALAR_CHANNELS: [ScalarChannel; 25] = scalar_channels![
        body_lean,
        body_lift,
        body_squash,
        breath,
        head_offset.dx,
        head_offset.dy,
        head_tilt,
        ear_l,
        ear_r,
        eye_open,
        pupil,
        gaze.dx,
        gaze.dy,
        mouth_open,
        tongue,
        whiskers,
        lid_tilt,
        eye_smile,
        paw_scale,
        shoulder_lift,
        tail_base,
        tail_curl,
        cover_eyes,
        tail_tuck,
        duck,
    ];

    pub fn lerp(a: &Pose, b: &Pose, t: f64) -> Pose {
        let mut out = a.clone();
        for k in Self::SCALAR_CHANNELS {
            (k.set)(&mut out, lerp((k.get)(a), (k.get)(b), t));
        }
        let mix = |x: &PawPose, y: &PawPose| PawPose {
            target: Point::lerp(x.target, y.target, t),
            shoulder: Point::lerp(x.shoulder, y.shoulder, t),
            elbow: Point::lerp(x.elbow, y.elbow, t),
            press: lerp(x.press, y.press, t),
        };
        out.paw_l = mix(&a.paw_l, &b.paw_l);
        out.paw_r = mix(&a.paw_r, &b.paw_r);
        if a.tail_angles.len() == b.tail_angles.len() {
            out.tail_angles = a
                .tail_angles
                .iter()
                .zip(&b.tail_angles)
                .map(|(x, y)| lerp(*x, *y, t))
                .collect();
        } else {
            out.tail_angles = if t < 0.5 {
                a.tail_angles.clone()
            } else {
                b.tail_angles.clone()
            };
        }
        out.zzz = if t < 0.5 { a.zzz } else { b.zzz };
        out.props = if t < 0.5 {
            a.props.clone()
        } else {
            b.props.clone()
        };
        out
    }
}
