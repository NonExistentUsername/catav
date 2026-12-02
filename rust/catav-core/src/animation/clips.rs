//! `Animation/Clips.swift`.

use crate::geom::{Point, lerp, smoothstep};
use crate::layout::CatLayout;
use crate::math::{max, min};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

/// A channel a clip can push. Values are *additive* deltas on top of the mode pose,
/// except `PawLWeight`/`PawRWeight`, which blend the paw toward the key's paw point.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum PoseChannel {
    BodyLean,
    BodyLift,
    BodySquash,
    HeadX,
    HeadY,
    HeadTilt,
    EarL,
    EarR,
    EyeOpen,
    Pupil,
    GazeX,
    GazeY,
    MouthOpen,
    Tongue,
    Whiskers,
    ShoulderLift,
    TailBase,
    TailCurl,
    PawLWeight,
    PawRWeight,
    EyeSmile,
    PawScale,
    /// Ducking behind the keyboard (`Pose.duck`).
    Duck,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ClipKey {
    pub t: f64,
    pub values: BTreeMap<PoseChannel, f64>,
    pub paw_l: Option<Point>,
    pub paw_r: Option<Point>,
}

impl ClipKey {
    /// `ClipKey(t, [channel: value, ...])` with no paw points.
    pub fn new(t: f64, values: &[(PoseChannel, f64)]) -> ClipKey {
        ClipKey {
            t,
            values: values.iter().copied().collect(),
            paw_l: None,
            paw_r: None,
        }
    }

    /// A key with a prebuilt channel map.
    pub fn with_map(t: f64, values: BTreeMap<PoseChannel, f64>) -> ClipKey {
        ClipKey {
            t,
            values,
            paw_l: None,
            paw_r: None,
        }
    }

    pub fn paw_l(mut self, p: Point) -> ClipKey {
        self.paw_l = Some(p);
        self
    }

    pub fn paw_r(mut self, p: Point) -> ClipKey {
        self.paw_r = Some(p);
        self
    }
}

/// Swift's `values.merging(other) { $1 }` on channel values: `other`'s value wins a clash.
pub(crate) fn merging(
    values: &[(PoseChannel, f64)],
    other: &[(PoseChannel, f64)],
) -> Vec<(PoseChannel, f64)> {
    let mut merged: BTreeMap<PoseChannel, f64> = values.iter().copied().collect();
    merged.extend(other.iter().copied());
    merged.into_iter().collect()
}

/// Swift's `values.merging(other) { a, _ in a }` on channel values: `values`' own value wins a
/// clash.
pub(crate) fn merging_keeping(
    values: &[(PoseChannel, f64)],
    other: &[(PoseChannel, f64)],
) -> Vec<(PoseChannel, f64)> {
    let mut merged: BTreeMap<PoseChannel, f64> = other.iter().copied().collect();
    merged.extend(values.iter().copied());
    merged.into_iter().collect()
}

/// Names a clip in the catalog's clip library.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct ClipID(&'static str);

impl ClipID {
    pub const fn new(name: &'static str) -> ClipID {
        ClipID(name)
    }

    pub fn name(&self) -> &'static str {
        self.0
    }
}

impl fmt::Display for ClipID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct ClipSample {
    pub values: BTreeMap<PoseChannel, f64>,
    pub paw_l: Option<Point>,
    pub paw_r: Option<Point>,
}

/// A named moment in a clip, in seconds from its start. Layers hear it as a `ClipEvent.marker`.
#[derive(Clone, PartialEq, Debug)]
pub struct ClipMarker {
    pub name: String,
    pub at: f64,
}

impl ClipMarker {
    pub fn new(name: &str, at: f64) -> ClipMarker {
        ClipMarker {
            name: name.to_string(),
            at,
        }
    }
}

/// Keyframed motion with smooth (ease-in-out) interpolation between keys.
#[derive(Clone, PartialEq, Debug)]
pub struct Clip {
    /// Set by the `ClipSpec` that builds it.
    pub(crate) id: ClipID,
    pub duration: f64,
    pub keys: Vec<ClipKey>,
    pub loops: bool,
    /// Named moments; they fire as events on non-looping clips only.
    pub markers: Vec<ClipMarker>,
}

impl Clip {
    /// Swift's initializer with `loops: false, markers: []` defaulted.
    pub fn new(duration: f64, keys: Vec<ClipKey>) -> Clip {
        Clip {
            id: ClipID::new(""),
            duration,
            keys,
            loops: false,
            markers: vec![],
        }
    }

    pub fn looping(mut self) -> Clip {
        self.loops = true;
        self
    }

    pub fn with_markers(mut self, markers: Vec<ClipMarker>) -> Clip {
        self.markers = markers;
        self
    }

    pub fn id(&self) -> ClipID {
        self.id
    }

    pub fn sample(&self, time: f64) -> ClipSample {
        let mut t = time;
        if self.loops {
            t %= self.duration;
        }
        t = min(max(t, 0.0), self.duration);
        let Some(next_index) = self.keys.iter().position(|k| k.t >= t) else {
            return Self::sample_of(self.keys.last().unwrap());
        };
        if next_index == 0 {
            return Self::sample_of(&self.keys[0]);
        }
        let a = &self.keys[next_index - 1];
        let b = &self.keys[next_index];
        let u = smoothstep((t - a.t) / max(b.t - a.t, 1e-9));
        let mut out = ClipSample::default();
        let channels: BTreeSet<PoseChannel> =
            a.values.keys().chain(b.values.keys()).copied().collect();
        for ch in channels {
            out.values.insert(
                ch,
                lerp(
                    a.values.get(&ch).copied().unwrap_or(0.0),
                    b.values.get(&ch).copied().unwrap_or(0.0),
                    u,
                ),
            );
        }
        out.paw_l = Self::blend(
            self.point(|k| k.paw_l, next_index - 1, -1),
            self.point(|k| k.paw_l, next_index, 1),
            u,
        );
        out.paw_r = Self::blend(
            self.point(|k| k.paw_r, next_index - 1, -1),
            self.point(|k| k.paw_r, next_index, 1),
            u,
        );
        out
    }

    fn sample_of(k: &ClipKey) -> ClipSample {
        ClipSample {
            values: k.values.clone(),
            paw_l: k.paw_l,
            paw_r: k.paw_r,
        }
    }

    /// The nearest paw point at or before (`step` -1) or at or after (`step` 1) key `i`.
    fn point(&self, kp: fn(&ClipKey) -> Option<Point>, i: usize, step: i64) -> Option<Point> {
        let mut j = i as i64;
        while j >= 0 && (j as usize) < self.keys.len() {
            if let Some(p) = kp(&self.keys[j as usize]) {
                return Some(p);
            }
            j += step;
        }
        None
    }

    fn blend(a: Option<Point>, b: Option<Point>, u: f64) -> Option<Point> {
        match (a, b) {
            (Some(a), Some(b)) => Some(Point::lerp(a, b, u)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }
    }

    /// Front paws reach toward the viewer; shared by the stretch activity and the break-nudge stretch.
    pub fn stretch_clip(d: f64, then_slow_blink: bool, a: &ClipAnchors) -> Clip {
        // Front paws reach toward the viewer, body sinks, eyes squeeze, a tremble at the peak,
        // then a small shake-off rebound.
        let reach: BTreeMap<PoseChannel, f64> = [
            (PoseChannel::PawLWeight, 1.0),
            (PoseChannel::PawRWeight, 1.0),
            (PoseChannel::PawScale, 0.15),
            (PoseChannel::BodySquash, 0.28),
            (PoseChannel::BodyLift, 6.0),
            (PoseChannel::HeadY, 7.0),
            (PoseChannel::MouthOpen, 0.7),
            (PoseChannel::EyeSmile, 0.5),
            (PoseChannel::EyeOpen, -0.6),
            (PoseChannel::EarL, 0.4),
            (PoseChannel::EarR, 0.4),
        ]
        .into_iter()
        .collect();
        let peak = |t: f64, dx: f64| {
            ClipKey::with_map(t, reach.clone())
                .paw_l(a.paw_l(78.0 + dx, 128.0))
                .paw_r(a.paw_r(122.0 - dx, 128.0))
        };
        use PoseChannel::*;
        let mut keys: Vec<ClipKey> = vec![
            ClipKey::new(0.0, &[]),
            ClipKey::new(d * 0.12, &[(HeadY, -1.0), (EarL, -0.1), (EarR, -0.1)]),
            ClipKey::new(
                d * 0.38,
                &[
                    (PawLWeight, 1.0),
                    (PawRWeight, 1.0),
                    (PawScale, 0.1),
                    (BodySquash, 0.2),
                    (BodyLift, 4.0),
                    (HeadY, 5.0),
                    (MouthOpen, 0.3),
                    (EyeSmile, 0.35),
                    (EyeOpen, -0.4),
                    (EarL, 0.3),
                    (EarR, 0.3),
                ],
            )
            .paw_l(a.paw_l(80.0, 124.0))
            .paw_r(a.paw_r(120.0, 124.0)),
            peak(d * 0.48, 0.0),
            peak(d * 0.52, 0.5),
            peak(d * 0.55, -0.5),
            peak(d * 0.58, 0.5),
            peak(d * 0.61, -0.5),
            peak(d * 0.64, 0.0),
            ClipKey::new(
                d * 0.8,
                &[(BodyLift, -2.0), (HeadY, -1.5), (EarL, -0.1), (EarR, -0.1)],
            ),
            ClipKey::new(d, &[]),
        ];
        let mut duration = d;
        if then_slow_blink {
            let last = keys.len() - 1;
            keys[last] = ClipKey::new(d, &[(EyeOpen, 0.12)]);
            keys.extend([
                ClipKey::new(d + 1.2, &[(EyeOpen, 0.12)]),
                ClipKey::new(d + 1.7, &[(EyeOpen, -0.94), (EyeSmile, 0.3)]),
                ClipKey::new(d + 2.1, &[(EyeOpen, -0.94), (EyeSmile, 0.3)]),
                ClipKey::new(d + 2.8, &[]),
            ]);
            duration = d + 2.8;
        }
        Clip::new(duration, keys)
    }
}

/// Re-anchors a point written for the standard layout onto another layout, so clips follow the
/// layout's face and paws.
#[derive(Clone, Copy, Debug)]
pub struct ClipAnchors {
    pub(crate) l: CatLayout,
    pub(crate) s: CatLayout,
}

impl ClipAnchors {
    pub fn new(l: &CatLayout) -> ClipAnchors {
        ClipAnchors {
            l: *l,
            s: CatLayout::standard(),
        }
    }

    pub fn paw_l(&self, x: f64, y: f64) -> Point {
        self.l.rest_paw_l + (Point::new(x, y) - self.s.rest_paw_l)
    }

    pub fn paw_r(&self, x: f64, y: f64) -> Point {
        self.l.rest_paw_r + (Point::new(x, y) - self.s.rest_paw_r)
    }

    pub fn mouth(&self, x: f64, y: f64) -> Point {
        self.l.mouth + (Point::new(x, y) - self.s.mouth)
    }

    pub fn eye_r(&self, x: f64, y: f64) -> Point {
        self.l.eye_r + (Point::new(x, y) - self.s.eye_r)
    }
}

/// A registered clip: its name (which becomes the clip's id), whether it may play mirrored, and how to
/// build it for a layout. Paw targets are written as points on the standard layout and re-anchored
/// with `ClipAnchors`.
#[derive(Clone)]
pub struct ClipSpec {
    pub id: ClipID,
    /// Played left-right mirrored half the time (decided when it starts).
    pub mirrors_randomly: bool,
    pub build: Arc<dyn Fn(&ClipAnchors) -> Clip + Send + Sync>,
}

impl ClipSpec {
    pub fn new(
        name: &'static str,
        mirrors_randomly: bool,
        build: impl Fn(&ClipAnchors) -> Clip + Send + Sync + 'static,
    ) -> ClipSpec {
        ClipSpec {
            id: ClipID::new(name),
            mirrors_randomly,
            build: Arc::new(build),
        }
    }

    pub fn clip_for(&self, layout: &CatLayout) -> Clip {
        let mut clip = (self.build)(&ClipAnchors::new(layout));
        clip.id = self.id;
        clip
    }

    /// `clip(for: .standard)`.
    pub fn clip(&self) -> Clip {
        self.clip_for(&CatLayout::standard())
    }
}
