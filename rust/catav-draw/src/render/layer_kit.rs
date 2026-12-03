//! `CatKit/Render/LayerKit.swift`: transforms about a canvas point and the path builders the
//! renderer shares (limbs, rails, a foreleg's edge, the tail, a raised paw's mitten).
//!
//! In Swift every part layer covers the whole 200 × 172 canvas with its anchor at the origin, so
//! paths are in canvas coordinates and a transform pivots about any canvas point. Display-list
//! nodes work the same way, so `group`, `shape`, `configure`, `noActions` and
//! `setContentsScale` have no counterpart: a node is drawn at the target's own resolution, and
//! nothing animates implicitly. `upright` is [`crate::display_list::TextRun::upright`].
//!
//! Transforms are built as Core Animation builds them, in `CGFloat`, as [`Affine`]s
//! (`CATransform3DConcat(a, b)` is `a.concatenating(&b)`: `a` first), and become a node's
//! `f32` transform last ([`transform`]).

use crate::display_list::Transform;
use crate::path::{Affine, MutablePath, Union, union_outline};
use catav_core::geom::{Point, Rect};
use catav_core::math::{max, min};
use std::f64::consts::PI;

/// `enum LayerKit`'s helpers.
pub struct LayerKit;

/// An `Affine` (a `CATransform3D` with only z-rotation, scale and translation) as a node's
/// transform.
pub fn transform(t: &Affine) -> Transform {
    Transform::from_row(
        t.a as f32,
        t.b as f32,
        t.c as f32,
        t.d as f32,
        t.tx as f32,
        t.ty as f32,
    )
}

/// `LayerKit.rails`' result: points along the curve, its left and right rails, and the half
/// widths there.
#[derive(Clone, Debug, Default)]
pub struct Rails {
    pub center: Vec<Point>,
    pub left: Vec<Point>,
    pub right: Vec<Point>,
    pub widths: Vec<f64>,
}

impl LayerKit {
    /// A rotation by `angle` about `p`.
    pub fn rotation(angle: f64, about: Point) -> Affine {
        let p = about;
        let mut t = Affine::translation(-p.x, -p.y);
        t = t.concatenating(&Affine::rotation(angle));
        t.concatenating(&Affine::translation(p.x, p.y))
    }

    /// A scale about `p`.
    pub fn scale(sx: f64, sy: f64, about: Point) -> Affine {
        let p = about;
        let mut t = Affine::translation(-p.x, -p.y);
        t = t.concatenating(&Affine::scale(sx, sy));
        t.concatenating(&Affine::translation(p.x, p.y))
    }

    pub fn translation(dx: f64, dy: f64) -> Affine {
        Affine::translation(dx, dy)
    }

    /// `CGPath(ellipseIn:)` centered on `c`.
    pub fn ellipse(c: Point, rx: f64, ry: f64) -> MutablePath {
        let mut p = MutablePath::new();
        p.add_ellipse(Rect::new(c.x - rx, c.y - ry, 2.0 * rx, 2.0 * ry));
        p
    }

    /// A limb as a filled outline that tapers from `start_width` to `end_width` along a smooth
    /// curve through `mid` (so elbows read as soft bends, not kinks). Swift's `samples` defaults
    /// to 12.
    pub fn tapered_limb(
        a: Point,
        mid: Point,
        c: Point,
        start_width: f64,
        end_width: f64,
        samples: i64,
    ) -> MutablePath {
        let control = mid * 2.0 - (a + c) * 0.5;
        let point = |t: f64| {
            let u = 1.0 - t;
            a * (u * u) + control * (2.0 * u * t) + c * (t * t)
        };
        let n = (samples.max(0) + 1) as usize;
        let (mut left, mut right) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..=samples {
            let t = i as f64 / samples as f64;
            let p = point(t);
            let (ahead, behind) = (point(min(t + 0.02, 1.0)), point(max(t - 0.02, 0.0)));
            let mut tangent = (ahead - behind).normalized();
            if tangent == Point::ZERO {
                tangent = Point::new(0.0, 1.0);
            }
            let n = Point::new(-tangent.y, tangent.x);
            let w = (start_width + (end_width - start_width) * t) / 2.0;
            left.push(p + n * w);
            right.push(p - n * w);
        }
        // Round cap at the shoulder end: a half circle from the right edge back to the left edge.
        let mut all = Vec::with_capacity(2 * n + 7);
        let (start, r) = (left[0] - a, start_width / 2.0);
        let a0 = start.y.atan2(start.x);
        all.extend(left);
        all.extend(right.into_iter().rev());
        for k in 1..8 {
            let ang = a0 + PI - PI * k as f64 / 8.0;
            all.push(a + Point::new(ang.cos(), ang.sin()) * r);
        }
        let mut path = MutablePath::new();
        path.add_lines(&all);
        path.close_subpath();
        path
    }

    /// Points along a quadratic from `a` to `c` with control `ctrl`, plus left and right rails
    /// offset by a width that tapers linearly.
    pub fn rails(
        a: Point,
        ctrl: Point,
        c: Point,
        start_width: f64,
        end_width: f64,
        samples: i64,
    ) -> Rails {
        let point = |t: f64| {
            let u = 1.0 - t;
            a * (u * u) + ctrl * (2.0 * u * t) + c * (t * t)
        };
        let n = (samples.max(0) + 1) as usize;
        let mut out = Rails {
            center: Vec::with_capacity(n),
            left: Vec::with_capacity(n),
            right: Vec::with_capacity(n),
            widths: Vec::with_capacity(n),
        };
        for i in 0..=samples {
            let t = i as f64 / samples as f64;
            let p = point(t);
            let mut tangent = (point(min(t + 0.02, 1.0)) - point(max(t - 0.02, 0.0))).normalized();
            if tangent == Point::ZERO {
                tangent = Point::new(0.0, 1.0);
            }
            let n = Point::new(-tangent.y, tangent.x);
            let w = (start_width + (end_width - start_width) * t) / 2.0;
            out.center.push(p);
            out.widths.push(w);
            out.left.push(p + n * w);
            out.right.push(p - n * w);
        }
        out
    }

    /// The dark edge of a foreleg as one continuous line: down the left rail (from 45% of the
    /// way, never at the shoulder), around the bottom of the paw, and back up the right rail.
    /// Short resting legs get only the lower ~200° of the paw.
    #[allow(clippy::too_many_arguments)]
    pub fn limb_edge(
        a: Point,
        mid: Point,
        c: Point,
        start_width: f64,
        end_width: f64,
        rx: f64,
        ry: f64,
    ) -> MutablePath {
        let ctrl = mid * 2.0 - (a + c) * 0.5;
        let r = Self::rails(a, ctrl, c, start_width, end_width, 20);
        let inside = |p: Point| {
            let (dx, dy) = ((p.x - c.x) / rx, (p.y - c.y) / ry);
            dx * dx + dy * dy <= 1.0
        };
        let angle = |p: Point| ((p.y - c.y) / ry).atan2((p.x - c.x) / rx);
        let on_paw = |t: f64| Point::new(c.x + rx * t.cos(), c.y + ry * t.sin());
        // Rail points from 45% until the rail enters the paw.
        let segment = |rail: &[Point]| {
            let mut out = Vec::with_capacity(rail.len());
            for (i, p) in rail.iter().enumerate() {
                if i as f64 / 20.0 < 0.45 {
                    continue;
                }
                if inside(*p) {
                    break;
                }
                out.push(*p);
            }
            out
        };
        let long = a.distance(c) > 18.0;
        let left = if long { segment(&r.left) } else { vec![] };
        let right = if long { segment(&r.right) } else { vec![] };
        if let (Some(&l), Some(&rr)) = (left.last(), right.last()) {
            // From the left rail's entry, sweep through the bottom of the paw to the right rail's
            // entry.
            let start = angle(l);
            let mut end = angle(rr);
            let bottom = PI / 2.0;
            // Choose the direction that passes the bottom (y-down: +π/2).
            let passes_bottom = |from: f64, to: f64| {
                let (lo, hi) = (min(from, to), max(from, to));
                let within = |v: f64| lo <= v && v <= hi;
                within(bottom) || within(bottom - 2.0 * PI) || within(bottom + 2.0 * PI)
            };
            if !passes_bottom(start, end) {
                end += if end > start { -2.0 * PI } else { 2.0 * PI };
            }
            let mut joined = MutablePath::with_capacity(left.len() + 25 + right.len());
            joined.move_to(left[0]);
            for p in &left[1..] {
                joined.add_line(*p);
            }
            for k in 0..=24 {
                joined.add_line(on_paw(start + (end - start) * k as f64 / 24.0));
            }
            for p in right.iter().rev() {
                joined.add_line(*p);
            }
            return joined;
        }
        let mut path = MutablePath::with_capacity(21);
        let (start, end) = (-0.17, PI + 0.17);
        for k in 0..=20 {
            let p = on_paw(start + (end - start) * k as f64 / 20.0);
            if k == 0 {
                path.move_to(p);
            } else {
                path.add_line(p);
            }
        }
        path
    }

    /// A filled outline along a polyline that tapers and ends in round caps (the tail). Empty
    /// for fewer than two points.
    pub fn tapered_stroke(pts: &[Point], start_width: f64, end_width: f64) -> MutablePath {
        if pts.len() < 2 {
            return MutablePath::new();
        }
        // Smooth the polyline first (Catmull-Rom sampled), then offset.
        let last = pts.len() - 1;
        let mut smooth = Vec::with_capacity(4 * last + 1);
        for i in 0..last {
            let p0 = pts[i.saturating_sub(1)];
            let (p1, p2) = (pts[i], pts[i + 1]);
            let p3 = pts[if i + 2 < last { i + 2 } else { last }];
            for s in 0..4 {
                let t = s as f64 / 4.0;
                let t2 = t * t;
                let t3 = t2 * t;
                let x = 0.5
                    * ((2.0 * p1.x)
                        + (-p0.x + p2.x) * t
                        + (2.0 * p0.x - 5.0 * p1.x + 4.0 * p2.x - p3.x) * t2
                        + (-p0.x + 3.0 * p1.x - 3.0 * p2.x + p3.x) * t3);
                let y = 0.5
                    * ((2.0 * p1.y)
                        + (-p0.y + p2.y) * t
                        + (2.0 * p0.y - 5.0 * p1.y + 4.0 * p2.y - p3.y) * t2
                        + (-p0.y + 3.0 * p1.y - 3.0 * p2.y + p3.y) * t3);
                smooth.push(Point::new(x, y));
            }
        }
        smooth.push(pts[last]);
        let n = smooth.len();
        let (mut left, mut right) = (Vec::with_capacity(n), Vec::with_capacity(n));
        for i in 0..n {
            let t = i as f64 / (n - 1) as f64;
            let ahead = smooth[if i + 1 < n - 1 { i + 1 } else { n - 1 }];
            let mut tangent = (ahead - smooth[i.saturating_sub(1)]).normalized();
            if tangent == Point::ZERO {
                tangent = Point::new(1.0, 0.0);
            }
            let normal = Point::new(-tangent.y, tangent.x);
            let w = (start_width + (end_width - start_width) * t) / 2.0;
            left.push(smooth[i] + normal * w);
            right.push(smooth[i] - normal * w);
        }
        let cap = |c: Point, p: Point, radius: f64| -> Vec<Point> {
            let a0 = (p.y - c.y).atan2(p.x - c.x);
            (1..8)
                .map(|k| {
                    let ang = a0 - PI * k as f64 / 8.0;
                    c + Point::new(ang.cos(), ang.sin()) * radius
                })
                .collect()
        };
        let tip_cap = cap(smooth[n - 1], left[n - 1], end_width / 2.0);
        let base_cap = cap(smooth[0], right[0], start_width / 2.0);
        let mut all = Vec::with_capacity(2 * n + tip_cap.len() + base_cap.len());
        all.extend(left);
        all.extend(tip_cap);
        all.extend(right.into_iter().rev());
        all.extend(base_cap);
        let mut path = MutablePath::new();
        path.add_lines(&all);
        path.close_subpath();
        path
    }

    /// A raised paw: an ellipse whose long axis follows `u`, with three toe bumps at the far end
    /// (`base.union(toes)`). `None` when nothing has area.
    pub fn mitten(c: Point, u: Point, rx: f64, ry: f64) -> Option<Union> {
        // The ellipse's y axis along u.
        let angle = u.y.atan2(u.x) - PI / 2.0;
        let t = Affine::translation(c.x, c.y).rotated(angle);
        let mut base = MutablePath::new();
        base.add_ellipse(Rect::new(-rx, -ry, 2.0 * rx, 2.0 * ry));
        let base = base.copy_using(&t);
        let v = Point::new(-u.y, u.x);
        let mut toes = MutablePath::new();
        for (dv, du) in [(-0.55, 0.62), (0.0, 0.80), (0.55, 0.62)] {
            let tc = c + v * (dv * rx) + u * (du * ry);
            toes.add_path(&Self::ellipse(tc, 0.34 * rx, 0.34 * rx), &Affine::IDENTITY);
        }
        union_outline(&base.path()?, &toes.path()?)
    }

    /// A quadratic curve from `a` to `c` that passes through `b` at its midpoint.
    pub fn curve(a: Point, b: Point, c: Point) -> MutablePath {
        let control = b * 2.0 - (a + c) * 0.5;
        let mut p = MutablePath::new();
        p.move_to(a);
        p.add_quad_curve(c, control);
        p
    }
}
