//! `path::union_outline`'s domain (Task 3 handed it over with only a four-point limb tested):
//! contained, disjoint and tangent parts, and the renderer's real per-frame union, a raised paw's
//! `taperedLimb ∪ mitten`, across the range a raised paw takes.
//!
//! Each case checks the outline against the parts it outlines, on the curves themselves
//! (flattened to 0.02 units): every point of the outline lies on the edge of some part and inside
//! none (a stray piece kept inside another part fails), and every point of a part's edge that no
//! other part covers lies on the outline (a dropped piece fails). Points within 0.02 units of an
//! edge count as on it: `union_outline` places its cuts to about 0.01 units.

use catav_core::behavior::paw_planner::Paw;
use catav_core::geom::{Point, Rect, clamp};
use catav_core::layout::CatLayout;
use catav_core::math::{max, min};
use catav_draw::path::{MutablePath, Union, union_outline};
use catav_draw::render::cat_renderer::CatRenderer;
use catav_draw::render::layer_kit::LayerKit;
use tiny_skia::{Path, PathSegment};

/// How close to an edge counts as on it, in canvas units.
const EPS: f64 = 0.02;

fn circle(c: (f64, f64), r: f64) -> Path {
    ellipse(c, r, r)
}

fn ellipse(c: (f64, f64), rx: f64, ry: f64) -> Path {
    let mut p = MutablePath::new();
    p.add_ellipse(Rect::new(c.0 - rx, c.1 - ry, 2.0 * rx, 2.0 * ry));
    p.path().unwrap()
}

type P = (f64, f64);

/// Each subpath of `path` as points about `step` apart (curves sampled, lines split), with
/// whether it is closed.
fn flatten(path: &Path, step: f64) -> Vec<(Vec<P>, bool)> {
    let mut out: Vec<(Vec<P>, bool)> = Vec::new();
    let mut cur: Vec<P> = Vec::new();
    let mut last = (0.0, 0.0);
    let at = |p: tiny_skia::Point| (p.x as f64, p.y as f64);
    let sample = |cur: &mut Vec<P>, f: &dyn Fn(f64) -> P, len: f64| {
        let n = ((len / step).ceil() as usize).max(1);
        for k in 1..=n {
            cur.push(f(k as f64 / n as f64));
        }
    };
    let lerp = |a: P, b: P, t: f64| (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
    let dist = |a: P, b: P| (a.0 - b.0).hypot(a.1 - b.1);
    for seg in path.segments() {
        match seg {
            PathSegment::MoveTo(m) => {
                if cur.len() > 1 {
                    out.push((std::mem::take(&mut cur), false));
                }
                cur.clear();
                last = at(m);
                cur.push(last);
            }
            PathSegment::LineTo(q) => {
                let (a, b) = (last, at(q));
                sample(&mut cur, &|t| lerp(a, b, t), dist(a, b));
                last = b;
            }
            PathSegment::QuadTo(c, q) => {
                let (a, c, b) = (last, at(c), at(q));
                sample(
                    &mut cur,
                    &|t| lerp(lerp(a, c, t), lerp(c, b, t), t),
                    dist(a, c) + dist(c, b),
                );
                last = b;
            }
            PathSegment::CubicTo(c1, c2, q) => {
                let (a, c1, c2, b) = (last, at(c1), at(c2), at(q));
                let f = |t: f64| {
                    let (ab, bc, cd) = (lerp(a, c1, t), lerp(c1, c2, t), lerp(c2, b, t));
                    lerp(lerp(ab, bc, t), lerp(bc, cd, t), t)
                };
                sample(&mut cur, &f, dist(a, c1) + dist(c1, c2) + dist(c2, b));
                last = b;
            }
            PathSegment::Close => {
                let first = cur[0];
                let a = last;
                sample(&mut cur, &|t| lerp(a, first, t), dist(a, first));
                out.push((std::mem::take(&mut cur), true));
                last = first;
            }
        }
    }
    if cur.len() > 1 {
        out.push((cur, false));
    }
    out
}

/// A polyline in chunks of edges with their boxes, so a point only meets the edges near it.
struct Poly {
    pts: Vec<P>,
    /// Each chunk's box (min, max) and the edges it holds.
    chunks: Vec<((P, P), std::ops::Range<usize>)>,
}

impl Poly {
    fn new(pts: Vec<P>, closed: bool) -> Poly {
        let edges = if closed { pts.len() } else { pts.len() - 1 };
        let mut chunks = Vec::new();
        let mut i = 0;
        while i < edges {
            let r = i..(i + 16).min(edges);
            let mut lo = (f64::INFINITY, f64::INFINITY);
            let mut hi = (f64::NEG_INFINITY, f64::NEG_INFINITY);
            for e in r.clone() {
                for q in [pts[e], pts[(e + 1) % pts.len()]] {
                    lo = (min(lo.0, q.0), min(lo.1, q.1));
                    hi = (max(hi.0, q.0), max(hi.1, q.1));
                }
            }
            chunks.push(((lo, hi), r.clone()));
            i = r.end;
        }
        Poly { pts, chunks }
    }

    fn edge(&self, e: usize) -> (P, P) {
        (self.pts[e], self.pts[(e + 1) % self.pts.len()])
    }

    /// Whether `q` is within `eps` of the polyline.
    fn near(&self, q: P, eps: f64) -> bool {
        self.chunks.iter().any(|((lo, hi), r)| {
            q.0 >= lo.0 - eps
                && q.0 <= hi.0 + eps
                && q.1 >= lo.1 - eps
                && q.1 <= hi.1 + eps
                && r.clone().any(|e| {
                    let (a, b) = self.edge(e);
                    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                    let len2 = dx * dx + dy * dy;
                    let t = if len2 == 0.0 {
                        0.0
                    } else {
                        clamp(((q.0 - a.0) * dx + (q.1 - a.1) * dy) / len2, 0.0, 1.0)
                    };
                    (q.0 - (a.0 + dx * t)).hypot(q.1 - (a.1 + dy * t)) <= eps
                })
        })
    }

    /// Whether `q` is inside the (closed) polygon, non-zero winding.
    fn inside(&self, q: P) -> bool {
        let mut w = 0;
        for ((lo, hi), r) in &self.chunks {
            if q.1 < lo.1 || q.1 > hi.1 || q.0 > hi.0 {
                continue;
            }
            for e in r.clone() {
                let (a, b) = self.edge(e);
                let side = (b.0 - a.0) * (q.1 - a.1) - (q.0 - a.0) * (b.1 - a.1);
                if a.1 <= q.1 && b.1 > q.1 && side > 0.0 {
                    w += 1;
                } else if a.1 > q.1 && b.1 <= q.1 && side < 0.0 {
                    w -= 1;
                }
            }
        }
        w != 0
    }
}

/// Holds `u`'s outline to the edge of the union of `parts`' closed subpaths.
fn assert_outline_is_the_edge(u: &Union, parts: &[&Path], what: &str) {
    let parts: Vec<Poly> = parts
        .iter()
        .flat_map(|p| flatten(p, 0.05))
        .filter(|(_, closed)| *closed)
        .map(|(pts, closed)| Poly::new(pts, closed))
        .collect();
    let outline: Vec<Poly> = flatten(u.outline().expect("an outline"), 0.05)
        .into_iter()
        .map(|(pts, closed)| Poly::new(pts, closed))
        .collect();
    // Strictly inside a part: inside it and off its edge.
    let buried = |q: P, skip: Option<usize>| {
        parts
            .iter()
            .enumerate()
            .any(|(k, part)| Some(k) != skip && part.inside(q) && !part.near(q, EPS))
    };
    for line in &outline {
        for &q in line.pts.iter().step_by(2) {
            let on_an_edge = parts.iter().any(|part| part.near(q, EPS));
            assert!(
                on_an_edge && !buried(q, None),
                "{what}: the outline at ({:.3}, {:.3}) is off the union's edge",
                q.0,
                q.1
            );
        }
    }
    let mut edge_points = 0;
    for (k, part) in parts.iter().enumerate() {
        for &q in part.pts.iter().step_by(2) {
            if buried(q, Some(k)) {
                continue;
            }
            edge_points += 1;
            assert!(
                outline.iter().any(|line| line.near(q, EPS)),
                "{what}: the union's edge at ({:.3}, {:.3}) is off the outline",
                q.0,
                q.1
            );
        }
    }
    assert!(edge_points > 0, "{what}: no edge");
}

/// The check itself: an outline missing a part's edge, or keeping an edge inside another part,
/// fails it.
#[test]
#[should_panic(expected = "is off the outline")]
fn the_check_catches_a_dropped_piece() {
    let (a, b, c) = (
        circle((10.0, 10.0), 4.0),
        circle((13.0, 10.0), 4.0),
        circle((30.0, 10.0), 3.0),
    );
    let u = union_outline(&a, &b).unwrap();
    assert_outline_is_the_edge(&u, &[&a, &b, &c], "dropped");
}

#[test]
#[should_panic(expected = "is off the union's edge")]
fn the_check_catches_a_stray_piece() {
    let (a, b) = (circle((10.0, 10.0), 4.0), circle((13.0, 10.0), 4.0));
    // `a`'s whole outline (a part inside it adds nothing), held to `a ∪ b`: the arc of `a`
    // inside `b` is a stray piece.
    let whole = union_outline(&a, &circle((9.0, 10.0), 1.0)).unwrap();
    assert_outline_is_the_edge(&whole, &[&a, &b], "stray");
}

#[test]
fn a_contained_part_leaves_no_outline() {
    let big = circle((20.0, 20.0), 10.0);
    let small = circle((22.0, 21.0), 3.0);
    for (a, b) in [(&big, &small), (&small, &big)] {
        let u = union_outline(a, b).unwrap();
        assert_outline_is_the_edge(&u, &[a, b], "contained");
        let o = u.outline().unwrap().bounds();
        assert!((o.left() - 10.0).abs() < 1e-4 && (o.right() - 30.0).abs() < 1e-4);
    }
}

#[test]
fn disjoint_parts_keep_both_outlines() {
    let (a, b) = (circle((10.0, 10.0), 4.0), circle((30.0, 12.0), 5.0));
    let u = union_outline(&a, &b).unwrap();
    assert_outline_is_the_edge(&u, &[&a, &b], "disjoint");
    let o = u.outline().unwrap().bounds();
    assert!((o.left() - 6.0).abs() < 1e-4 && (o.right() - 35.0).abs() < 1e-4);
}

#[test]
fn tangent_parts_touch_without_a_gap_or_a_stray_piece() {
    // Outside each other, at one point.
    let (a, b) = (circle((10.0, 10.0), 5.0), circle((20.0, 10.0), 5.0));
    let u = union_outline(&a, &b).unwrap();
    assert_outline_is_the_edge(&u, &[&a, &b], "tangent outside");
    // One inside the other, touching its edge.
    let (a, b) = (circle((20.0, 20.0), 10.0), circle((26.0, 20.0), 4.0));
    let u = union_outline(&a, &b).unwrap();
    assert_outline_is_the_edge(&u, &[&a, &b], "tangent inside");
    // An ellipse resting on a side of a square, touching it along no length.
    let mut square = MutablePath::new();
    square.add_rect(Rect::new(0.0, 14.0, 20.0, 10.0));
    let (a, b) = (ellipse((10.0, 10.0), 6.0, 4.0), square.path().unwrap());
    let u = union_outline(&a, &b).unwrap();
    assert_outline_is_the_edge(&u, &[&a, &b], "tangent to a side");
}

/// `CatRenderer.apply`'s raised paw: `taperedLimb` from the shoulder through the bow to the
/// paw, united with `LayerKit.mitten` there, as the edge stroke is drawn.
fn raised_paw(paw: Paw, target: Point, scale: f64) -> Option<(Union, Path, Path)> {
    let layout = CatLayout::standard();
    let shoulder = layout.shoulder(paw);
    let d = layout.depth(target.y);
    let end_width = layout.paw_end_width * d * min(scale, 1.15);
    let control = CatRenderer::bow_control(shoulder, target, paw);
    let limb = LayerKit::tapered_limb(
        shoulder,
        control,
        target,
        layout.upper_arm_width,
        end_width,
        12,
    );
    let mut u = (target - shoulder).normalized();
    if u == Point::ZERO {
        u = Point::new(0.0, 1.0);
    }
    let mitten = LayerKit::mitten(target, u, 7.0 * scale, 6.0 * scale)?;
    let limb = limb.path()?;
    let united = union_outline(&limb, mitten.path())?;
    Some((united, limb, mitten.path().clone()))
}

/// Raised paws (the paw above its shoulder by more than 4) wherever the foreleg reaches: over
/// the eyes, the mouth, past the head and out to the sides, at the sizes a paw is drawn at.
#[test]
fn raised_paw_outlines_hold_across_their_range() {
    let layout = CatLayout::standard();
    let reach = layout.foreleg.max_reach();
    let mut checked = 0;
    for paw in Paw::ALL {
        let shoulder = layout.shoulder(paw);
        for scale in [1.0, 1.15, 1.35] {
            let mut y = 30.0;
            while y < shoulder.y - 4.0 {
                let mut x = shoulder.x - 40.0;
                while x <= shoulder.x + 40.0 {
                    let target = Point::new(x, y);
                    if target.distance(shoulder) <= reach {
                        let (u, limb, mitten) = raised_paw(paw, target, scale).expect("a union");
                        assert_outline_is_the_edge(
                            &u,
                            &[&limb, &mitten],
                            &format!("{paw:?} paw at ({x}, {y}) ×{scale}"),
                        );
                        checked += 1;
                    }
                    x += 5.0;
                }
                y += 4.5;
            }
        }
    }
    assert!(checked > 100, "{checked} paws");
}
