//! Paths built exactly as Core Graphics builds them: the same elements, start points,
//! directions and control points (κ = 0.5522847498), checked point for point against CG's own
//! output in `tests/primitives.rs`. Matching CG's construction keeps shapes from drifting by a
//! sub-pixel and keeps non-zero fills of several shapes in one path free of holes.
//!
//! [`MutablePath`] is `CGMutablePath` in `f64` (CGFloat); `path()` hands the result to tiny-skia.
//! [`Affine`] is `CGAffineTransform`. [`union_outline`] stands in for `CGPath.union`, which
//! tiny-skia lacks.

use crate::display_list::{Node, NodeId, Paint, Stroke};
use catav_core::geom::{Point, Rect};
use std::f64::consts::{FRAC_PI_2, TAU};
use tiny_skia::{Path, PathBuilder, PathSegment};

/// CG's control-point factor for a quarter turn (ellipses, rounded corners, 90° arc segments),
/// with CG's own rounding.
pub const KAPPA: f64 = 0.5522847498;

/// Full turns an arc is drawn for at most.
pub const MAX_ARC_TURNS: f64 = 4.0;

/// One element of a path, with CG's point order (`CGPathElement.points`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum PathElement {
    MoveTo(Point),
    LineTo(Point),
    /// Control point, then end point.
    QuadCurveTo(Point, Point),
    /// Two control points, then end point.
    CurveTo(Point, Point, Point),
    CloseSubpath,
}

/// `CGAffineTransform`: `x' = a·x + c·y + tx`, `y' = b·x + d·y + ty`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Affine {
    pub const IDENTITY: Affine = Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        tx: 0.0,
        ty: 0.0,
    };

    /// `CGAffineTransform(translationX:y:)`.
    pub fn translation(tx: f64, ty: f64) -> Affine {
        Affine {
            tx,
            ty,
            ..Affine::IDENTITY
        }
    }

    /// `CGAffineTransform(scaleX:y:)`.
    pub fn scale(sx: f64, sy: f64) -> Affine {
        Affine {
            a: sx,
            d: sy,
            ..Affine::IDENTITY
        }
    }

    /// `CGAffineTransform(rotationAngle:)`.
    pub fn rotation(angle: f64) -> Affine {
        let (s, c) = (angle.sin(), angle.cos());
        Affine {
            a: c,
            b: s,
            c: -s,
            d: c,
            tx: 0.0,
            ty: 0.0,
        }
    }

    /// `self.concatenating(t2)`: `self` applies first, then `t2`.
    pub fn concatenating(&self, t2: &Affine) -> Affine {
        let t1 = self;
        Affine {
            a: t1.a * t2.a + t1.b * t2.c,
            b: t1.a * t2.b + t1.b * t2.d,
            c: t1.c * t2.a + t1.d * t2.c,
            d: t1.c * t2.b + t1.d * t2.d,
            tx: t1.tx * t2.a + t1.ty * t2.c + t2.tx,
            ty: t1.tx * t2.b + t1.ty * t2.d + t2.ty,
        }
    }

    /// `translatedBy(x:y:)`: the translation applies first, then `self`.
    pub fn translated_by(&self, tx: f64, ty: f64) -> Affine {
        Affine::translation(tx, ty).concatenating(self)
    }

    /// `scaledBy(x:y:)`: the scale applies first, then `self`.
    pub fn scaled_by(&self, sx: f64, sy: f64) -> Affine {
        Affine::scale(sx, sy).concatenating(self)
    }

    /// `rotated(by:)`: the rotation applies first, then `self`.
    pub fn rotated(&self, angle: f64) -> Affine {
        Affine::rotation(angle).concatenating(self)
    }

    /// `point.applying(self)`.
    pub fn apply(&self, p: Point) -> Point {
        Point::new(
            self.a * p.x + self.c * p.y + self.tx,
            self.b * p.x + self.d * p.y + self.ty,
        )
    }
}

/// `CGMutablePath`: elements in CGFloat, appended as CG appends them.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct MutablePath {
    elements: Vec<PathElement>,
    /// Where the current subpath started; `close_subpath` returns there.
    start: Option<Point>,
    current: Option<Point>,
}

impl MutablePath {
    pub fn new() -> MutablePath {
        MutablePath::default()
    }

    /// Empty, with room for `elements` elements (an ellipse is 6).
    pub fn with_capacity(elements: usize) -> MutablePath {
        MutablePath {
            elements: Vec::with_capacity(elements),
            ..MutablePath::default()
        }
    }

    pub fn elements(&self) -> &[PathElement] {
        &self.elements
    }

    pub fn is_empty(&self) -> bool {
        self.elements.is_empty()
    }

    pub fn current_point(&self) -> Option<Point> {
        self.current
    }

    fn push(&mut self, e: PathElement) {
        match e {
            PathElement::MoveTo(p) => {
                self.start = Some(p);
                self.current = Some(p);
            }
            PathElement::LineTo(p)
            | PathElement::QuadCurveTo(_, p)
            | PathElement::CurveTo(_, _, p) => self.current = Some(p),
            // After a close, CG starts the next subpath where the closed one started.
            PathElement::CloseSubpath => self.current = self.start,
        }
        // Room for an ellipse or a rounded rect at once, rather than growing from 4.
        if self.elements.capacity() == 0 {
            self.elements.reserve(8);
        }
        self.elements.push(e);
    }

    pub fn move_to(&mut self, p: Point) {
        self.push(PathElement::MoveTo(p));
    }

    /// `addLine(to:)`. Without a current point CG adds nothing, and neither does this.
    pub fn add_line(&mut self, to: Point) {
        if self.current.is_some() {
            self.push(PathElement::LineTo(to));
        }
    }

    /// `addQuadCurve(to:control:)`.
    pub fn add_quad_curve(&mut self, to: Point, control: Point) {
        if self.current.is_some() {
            self.push(PathElement::QuadCurveTo(control, to));
        }
    }

    /// `addCurve(to:control1:control2:)`.
    pub fn add_curve(&mut self, to: Point, control1: Point, control2: Point) {
        if self.current.is_some() {
            self.push(PathElement::CurveTo(control1, control2, to));
        }
    }

    pub fn close_subpath(&mut self) {
        let open = matches!(
            self.elements.last(),
            Some(e) if *e != PathElement::CloseSubpath
        );
        if open {
            self.push(PathElement::CloseSubpath);
        }
    }

    /// `addLines(between:)`: a move to the first point, lines to the rest.
    pub fn add_lines(&mut self, between: &[Point]) {
        self.elements.reserve(between.len());
        if let Some((first, rest)) = between.split_first() {
            self.move_to(*first);
            for p in rest {
                self.add_line(*p);
            }
        }
    }

    /// `addRect(_:)` and `CGPath(rect:)`: from the min corner along +x, then +y, closed.
    pub fn add_rect(&mut self, r: Rect) {
        let (x0, y0, x1, y1) = (r.min_x(), r.min_y(), r.max_x(), r.max_y());
        self.move_to(Point::new(x0, y0));
        self.add_line(Point::new(x1, y0));
        self.add_line(Point::new(x1, y1));
        self.add_line(Point::new(x0, y1));
        self.close_subpath();
    }

    /// `addEllipse(in:)` and `CGPath(ellipseIn:)`: four cubics from (maxX, midY) toward maxY,
    /// the same direction as `add_rect`.
    pub fn add_ellipse(&mut self, r: Rect) {
        let (x0, y0, x1, y1) = (r.min_x(), r.min_y(), r.max_x(), r.max_y());
        let (cx, cy) = (r.mid_x(), r.mid_y());
        let (kx, ky) = (KAPPA * (r.width() / 2.0), KAPPA * (r.height() / 2.0));
        let p = Point::new;
        self.move_to(p(x1, cy));
        self.push(PathElement::CurveTo(
            p(x1, cy + ky),
            p(cx + kx, y1),
            p(cx, y1),
        ));
        self.push(PathElement::CurveTo(
            p(cx - kx, y1),
            p(x0, cy + ky),
            p(x0, cy),
        ));
        self.push(PathElement::CurveTo(
            p(x0, cy - ky),
            p(cx - kx, y0),
            p(cx, y0),
        ));
        self.push(PathElement::CurveTo(
            p(cx + kx, y0),
            p(x1, cy - ky),
            p(x1, cy),
        ));
        self.close_subpath();
    }

    /// `addRoundedRect(in:cornerWidth:cornerHeight:)` and `CGPath(roundedRect:…)`: from
    /// (maxX, midY), corners as quarter-ellipse cubics, the same direction as `add_rect`. CG
    /// traps on corners larger than half the rect; they are clamped here instead.
    pub fn add_rounded_rect(&mut self, r: Rect, corner_width: f64, corner_height: f64) {
        let cw = clamp_corner(corner_width, r.width());
        let ch = clamp_corner(corner_height, r.height());
        if cw == 0.0 || ch == 0.0 {
            self.add_rect(r);
            return;
        }
        let (x0, y0, x1, y1) = (r.min_x(), r.min_y(), r.max_x(), r.max_y());
        let (kw, kh) = (KAPPA * cw, KAPPA * ch);
        let p = Point::new;
        self.move_to(p(x1, r.mid_y()));
        self.add_line(p(x1, y1 - ch));
        self.push(PathElement::CurveTo(
            p(x1, y1 - ch + kh),
            p(x1 - cw + kw, y1),
            p(x1 - cw, y1),
        ));
        self.add_line(p(x0 + cw, y1));
        self.push(PathElement::CurveTo(
            p(x0 + cw - kw, y1),
            p(x0, y1 - ch + kh),
            p(x0, y1 - ch),
        ));
        self.add_line(p(x0, y0 + ch));
        self.push(PathElement::CurveTo(
            p(x0, y0 + ch - kh),
            p(x0 + cw - kw, y0),
            p(x0 + cw, y0),
        ));
        self.add_line(p(x1 - cw, y0));
        self.push(PathElement::CurveTo(
            p(x1 - cw + kw, y0),
            p(x1, y0 + ch - kh),
            p(x1, y0 + ch),
        ));
        self.close_subpath();
    }

    /// `addArc(center:radius:startAngle:endAngle:clockwise:)`. A line joins the current point
    /// (if any) to the arc's start. As CG does:
    /// - `clockwise` means decreasing angle;
    /// - counter-clockwise, the end moves up by whole turns only while it is below the start
    ///   (clockwise, down while above), so a sweep past a full turn is kept;
    /// - the sweep is cut into quarter turns plus a remainder, each one cubic.
    ///
    /// A non-finite sweep draws nothing past the start point, and a sweep is cut off after
    /// [`MAX_ARC_TURNS`] (more turns retrace the same circle), so no angle hangs or floods it.
    /// For CG's `transform:` variant, build the arc in a fresh path and use `copy_using`.
    pub fn add_arc(
        &mut self,
        center: Point,
        radius: f64,
        start_angle: f64,
        end_angle: f64,
        clockwise: bool,
    ) {
        let mut end = end_angle;
        if clockwise && end > start_angle {
            end -= ((end - start_angle) / TAU).ceil() * TAU;
            if end > start_angle {
                end -= TAU;
            }
        } else if !clockwise && end < start_angle {
            end += ((start_angle - end) / TAU).ceil() * TAU;
            if end < start_angle {
                end += TAU;
            }
        }
        let sweep = end - start_angle;
        let on = |a: f64| Point::new(center.x + radius * a.cos(), center.y + radius * a.sin());
        let first = on(start_angle);
        if self.current.is_some() {
            self.add_line(first);
        } else {
            self.move_to(first);
        }
        if !sweep.is_finite() {
            return;
        }
        let dir = if sweep < 0.0 { -1.0 } else { 1.0 };
        let mut left = catav_core::math::min(sweep.abs(), MAX_ARC_TURNS * TAU);
        let mut a0 = start_angle;
        while left > 0.0 {
            let step = if left < FRAC_PI_2 { left } else { FRAC_PI_2 };
            let a1 = a0 + dir * step;
            let k = if step == FRAC_PI_2 {
                KAPPA
            } else {
                4.0 / 3.0 * (step / 4.0).tan()
            };
            let h = dir * k * radius;
            let (p0, p1) = (on(a0), on(a1));
            self.push(PathElement::CurveTo(
                Point::new(p0.x - h * a0.sin(), p0.y + h * a0.cos()),
                Point::new(p1.x + h * a1.sin(), p1.y - h * a1.cos()),
                p1,
            ));
            a0 = a1;
            left -= step;
        }
    }

    /// `addArc(tangent1End:tangent2End:radius:)` (arct): a line from the current point to where
    /// a circle of `radius` touches the line current point → `tangent1_end`, then the short arc
    /// to where it touches `tangent1_end` → `tangent2_end`. Degenerate corners (no current
    /// point, zero radius, coincident or collinear points) get a line to `tangent1_end`.
    pub fn add_arc_tangent(&mut self, tangent1_end: Point, tangent2_end: Point, radius: f64) {
        let Some(p0) = self.current else {
            return;
        };
        let p1 = tangent1_end;
        let d0 = (p0 - p1).normalized();
        let d2 = (tangent2_end - p1).normalized();
        let cross = d0.x * d2.y - d0.y * d2.x;
        let dot = d0.x * d2.x + d0.y * d2.y;
        if radius <= 0.0 || d0 == Point::ZERO || d2 == Point::ZERO || cross.abs() < 1e-12 {
            self.add_line(p1);
            return;
        }
        let half = cross.abs().atan2(dot) / 2.0;
        let along = radius / half.tan();
        let t1 = p1 + d0 * along;
        let t2 = p1 + d2 * along;
        let center = p1 + (d0 + d2).normalized() * (radius / half.sin());
        let start = (t1.y - center.y).atan2(t1.x - center.x);
        let end = (t2.y - center.y).atan2(t2.x - center.x);
        // The legs turn counter-clockwise (y up) when (p1 − p0) × (p2 − p1) > 0, i.e. cross < 0.
        self.add_arc(center, radius, start, end, cross > 0.0);
    }

    /// `addPath(_:transform:)`: `other`'s elements, transformed, appended as they are.
    pub fn add_path(&mut self, other: &MutablePath, transform: &Affine) {
        for e in &other.elements {
            self.push(map_element(e, transform));
        }
    }

    /// `copy(using:)`: every point transformed.
    pub fn copy_using(&self, transform: &Affine) -> MutablePath {
        let mut out = MutablePath::new();
        out.add_path(self, transform);
        out
    }

    /// The path for tiny-skia (`f32`). `None` when it has nothing to draw: empty, a lone move,
    /// or non-finite points.
    pub fn path(&self) -> Option<Path> {
        if self.elements.is_empty() {
            return None;
        }
        // Sized up front: one allocation for the verbs and one for the points.
        let points = self
            .elements
            .iter()
            .map(|e| match e {
                PathElement::MoveTo(_) | PathElement::LineTo(_) => 1,
                PathElement::QuadCurveTo(..) => 2,
                PathElement::CurveTo(..) => 3,
                PathElement::CloseSubpath => 0,
            })
            .sum::<usize>();
        let mut pb = PathBuilder::with_capacity(self.elements.len() + 1, points + 1);
        let f = |p: Point| (p.x as f32, p.y as f32);
        for e in &self.elements {
            match *e {
                PathElement::MoveTo(p) => {
                    let (x, y) = f(p);
                    pb.move_to(x, y);
                }
                PathElement::LineTo(p) => {
                    let (x, y) = f(p);
                    pb.line_to(x, y);
                }
                PathElement::QuadCurveTo(c, p) => {
                    let ((cx, cy), (x, y)) = (f(c), f(p));
                    pb.quad_to(cx, cy, x, y);
                }
                PathElement::CurveTo(c1, c2, p) => {
                    let ((ax, ay), (bx, by), (x, y)) = (f(c1), f(c2), f(p));
                    pb.cubic_to(ax, ay, bx, by, x, y);
                }
                PathElement::CloseSubpath => pb.close(),
            }
        }
        pb.finish()
    }
}

fn clamp_corner(corner: f64, side: f64) -> f64 {
    catav_core::math::min(catav_core::math::max(corner, 0.0), side / 2.0)
}

fn map_element(e: &PathElement, t: &Affine) -> PathElement {
    match *e {
        PathElement::MoveTo(p) => PathElement::MoveTo(t.apply(p)),
        PathElement::LineTo(p) => PathElement::LineTo(t.apply(p)),
        PathElement::QuadCurveTo(c, p) => PathElement::QuadCurveTo(t.apply(c), t.apply(p)),
        PathElement::CurveTo(c1, c2, p) => {
            PathElement::CurveTo(t.apply(c1), t.apply(c2), t.apply(p))
        }
        PathElement::CloseSubpath => PathElement::CloseSubpath,
    }
}

/// `CGPath(ellipseIn:)`.
pub fn ellipse_in(rect: Rect) -> Option<Path> {
    let mut p = MutablePath::new();
    p.add_ellipse(rect);
    p.path()
}

/// `CGPath(roundedRect:cornerWidth:cornerHeight:)`.
pub fn rounded_rect(rect: Rect, rx: f64, ry: f64) -> Option<Path> {
    let mut p = MutablePath::new();
    p.add_rounded_rect(rect, rx, ry);
    p.path()
}

/// `CGPath(rect:)`.
pub fn rect(rect: Rect) -> Option<Path> {
    let mut p = MutablePath::new();
    p.add_rect(rect);
    p.path()
}

/// An arc on its own (`addArc(center:…)` on an empty path).
pub fn arc(center: Point, r: f64, start: f64, end: f64, clockwise: bool) -> Option<Path> {
    let mut p = MutablePath::new();
    p.add_arc(center, r, start, end, clockwise);
    p.path()
}

/// What CG's `a.union(b)` covers (both operands non-zero), drawn without a path boolean:
///
/// - **Parts:** every closed subpath of `a` and `b` is one region, rewound so all turn the same
///   way. [`Union::path`] holds them in one path, so a non-zero fill covers the union with no
///   hole where oppositely wound parts (the head's mirrored tufts) overlap.
/// - **Outline:** each part's outline is cut where it crosses another part, and the pieces lying
///   inside another part are dropped. What is left is exactly the union's outline, with CG's
///   curves. [`Union::outline`] holds it as open pieces, whose round caps meet where outlines
///   cross, which is the round join CG draws there.
///
/// Crossings are found on outlines cut into pieces of about 0.25 canvas units (under 0.01
/// units from the curves at the cat's radii), so a cut can sit up to about 0.01 units off.
///
/// **Domain** (`tests/union.rs`): parts whose outlines meet at isolated points. They may cross
/// any number of times, lie one inside another, lie apart, or touch at a tangent point; the
/// head's tufts and a raised paw's `taperedLimb ∪ mitten`, across the range a raised paw takes,
/// are all of this kind. Not handled:
/// - parts sharing a stretch of edge (collinear or coincident segments, identical parts): the
///   shared edge may be kept twice or dropped;
/// - a part with no net area (a bow-tie): it is left out;
/// - holes: every closed subpath is a part of its own, so a subpath inside another fills
///   instead of cutting a hole;
/// - a part crossing itself: its own crossings aren't cut.
///
/// A mask needs no outline: a fill and a stroke drawn into one mask (`Mask::Shapes`) cover
/// what CG's union of them covers, as the scarf masks do.
#[derive(Clone, Debug)]
pub struct Union {
    path: Path,
    outline: Option<Path>,
}

/// `a.union(b)`. `None` when neither has a part with any area.
pub fn union_outline(a: &Path, b: &Path) -> Option<Union> {
    let mut parts: Vec<Vec<Seg>> = Vec::new();
    for p in [a, b] {
        for sub in closed_subpaths(p) {
            let area = signed_area(&polygon(&sub));
            if area.abs() < 1e-9 {
                continue;
            }
            parts.push(if area < 0.0 { reverse(&sub) } else { sub });
        }
    }
    if parts.is_empty() {
        return None;
    }
    let mut pb = PathBuilder::new();
    for part in &parts {
        push_segs(&mut pb, part, true);
    }
    let path = pb.finish()?;
    Some(Union {
        path,
        outline: outline_of(&parts),
    })
}

impl Union {
    /// The whole union as one non-zero path: to fill, to mask with, or to unite again.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The union's outline, to stroke. `None` when every part lies inside another.
    pub fn outline(&self) -> Option<&Path> {
        self.outline.as_ref()
    }

    /// The union drawn as one `CAShapeLayer` with this path: `fill` over all of it, then
    /// `stroke` along its outline.
    pub fn node(&self, id: NodeId, fill: Option<Paint>, stroke: Option<Stroke>) -> Node {
        let mut children = Vec::new();
        if let Some(f) = fill {
            children.push(Node::shape(id, self.path.clone(), Some(f), None));
        }
        if let (Some(s), Some(o)) = (stroke, &self.outline) {
            children.push(Node::shape(id, o.clone(), None, Some(s)));
        }
        Node::group(id, children)
    }
}

type P = (f64, f64);

/// One piece of a subpath, start point included.
#[derive(Clone, Copy, Debug)]
enum Seg {
    Line(P, P),
    Quad(P, P, P),
    Cubic(P, P, P, P),
}

fn lerp(a: P, b: P, t: f64) -> P {
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

impl Seg {
    fn start(&self) -> P {
        match *self {
            Seg::Line(a, _) | Seg::Quad(a, _, _) | Seg::Cubic(a, _, _, _) => a,
        }
    }

    fn at(&self, t: f64) -> P {
        match *self {
            Seg::Line(a, b) => lerp(a, b, t),
            Seg::Quad(a, b, c) => lerp(lerp(a, b, t), lerp(b, c, t), t),
            Seg::Cubic(a, b, c, d) => {
                let (ab, bc, cd) = (lerp(a, b, t), lerp(b, c, t), lerp(c, d, t));
                lerp(lerp(ab, bc, t), lerp(bc, cd, t), t)
            }
        }
    }

    /// De Casteljau: the parts before and after `t`.
    fn split(&self, t: f64) -> (Seg, Seg) {
        match *self {
            Seg::Line(a, b) => {
                let m = lerp(a, b, t);
                (Seg::Line(a, m), Seg::Line(m, b))
            }
            Seg::Quad(a, b, c) => {
                let (ab, bc) = (lerp(a, b, t), lerp(b, c, t));
                let m = lerp(ab, bc, t);
                (Seg::Quad(a, ab, m), Seg::Quad(m, bc, c))
            }
            Seg::Cubic(a, b, c, d) => {
                let (ab, bc, cd) = (lerp(a, b, t), lerp(b, c, t), lerp(c, d, t));
                let (abc, bcd) = (lerp(ab, bc, t), lerp(bc, cd, t));
                let m = lerp(abc, bcd, t);
                (Seg::Cubic(a, ab, abc, m), Seg::Cubic(m, bcd, cd, d))
            }
        }
    }

    /// How many straight pieces stand in for it: about 0.25 canvas units each.
    fn pieces(&self) -> usize {
        let ctrl: Vec<P> = match *self {
            Seg::Line(..) => return 1,
            Seg::Quad(a, b, c) => vec![a, b, c],
            Seg::Cubic(a, b, c, d) => vec![a, b, c, d],
        };
        let len: f64 = ctrl
            .windows(2)
            .map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1))
            .sum();
        ((len / 0.25).ceil() as usize).clamp(4, 256)
    }

    /// The box around its control points, which holds the curve.
    fn bounds(&self) -> (P, P) {
        let pts: &[P] = match self {
            Seg::Line(a, b) => &[*a, *b],
            Seg::Quad(a, b, c) => &[*a, *b, *c],
            Seg::Cubic(a, b, c, d) => &[*a, *b, *c, *d],
        };
        let mut lo = pts[0];
        let mut hi = pts[0];
        for p in &pts[1..] {
            lo = (
                catav_core::math::min(lo.0, p.0),
                catav_core::math::min(lo.1, p.1),
            );
            hi = (
                catav_core::math::max(hi.0, p.0),
                catav_core::math::max(hi.1, p.1),
            );
        }
        (lo, hi)
    }

    fn reversed(&self) -> Seg {
        match *self {
            Seg::Line(a, b) => Seg::Line(b, a),
            Seg::Quad(a, b, c) => Seg::Quad(c, b, a),
            Seg::Cubic(a, b, c, d) => Seg::Cubic(d, c, b, a),
        }
    }
}

/// Every subpath of `p` as closed segments (the closing line made explicit when it has length).
fn closed_subpaths(p: &Path) -> Vec<Vec<Seg>> {
    let mut out = Vec::new();
    let mut cur: Vec<Seg> = Vec::new();
    let (mut start, mut last) = ((0.0, 0.0), (0.0, 0.0));
    let at = |p: tiny_skia::Point| (p.x as f64, p.y as f64);
    let mut flush = |cur: &mut Vec<Seg>, last: P, start: P| {
        if cur.is_empty() {
            return;
        }
        if last != start {
            cur.push(Seg::Line(last, start));
        }
        out.push(std::mem::take(cur));
    };
    for seg in p.segments() {
        match seg {
            PathSegment::MoveTo(m) => {
                flush(&mut cur, last, start);
                start = at(m);
                last = start;
            }
            PathSegment::LineTo(q) => {
                cur.push(Seg::Line(last, at(q)));
                last = at(q);
            }
            PathSegment::QuadTo(c, q) => {
                cur.push(Seg::Quad(last, at(c), at(q)));
                last = at(q);
            }
            PathSegment::CubicTo(c1, c2, q) => {
                cur.push(Seg::Cubic(last, at(c1), at(c2), at(q)));
                last = at(q);
            }
            PathSegment::Close => {
                flush(&mut cur, last, start);
                last = start;
            }
        }
    }
    flush(&mut cur, last, start);
    out
}

fn reverse(part: &[Seg]) -> Vec<Seg> {
    part.iter().rev().map(Seg::reversed).collect()
}

/// A closed part as a polygon, with each edge's segment and parameter range.
fn edges(part: &[Seg]) -> Vec<(P, P, usize, f64, f64)> {
    let mut out = Vec::new();
    for (i, s) in part.iter().enumerate() {
        let n = s.pieces();
        for k in 0..n {
            let (t0, t1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
            out.push((s.at(t0), s.at(t1), i, t0, t1));
        }
    }
    out
}

fn polygon(part: &[Seg]) -> Vec<P> {
    edges(part).iter().map(|e| e.0).collect()
}

/// A polygon's shoelace area: positive for CG's own direction (+x toward +y, as `add_ellipse`
/// and `add_rect` go).
fn signed_area(poly: &[P]) -> f64 {
    let n = poly.len();
    let mut twice = 0.0;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        twice += a.0 * b.1 - b.0 * a.1;
    }
    twice / 2.0
}

/// The winding number of a closed polygon around `x`.
fn winding(poly: &[P], x: P) -> i32 {
    let n = poly.len();
    let mut w = 0;
    for i in 0..n {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let side = (b.0 - a.0) * (x.1 - a.1) - (x.0 - a.0) * (b.1 - a.1);
        if a.1 <= x.1 && b.1 > x.1 && side > 0.0 {
            w += 1;
        } else if a.1 > x.1 && b.1 <= x.1 && side < 0.0 {
            w -= 1;
        }
    }
    w
}

/// The union's outline: every part cut at its crossings with the others, the pieces inside
/// another part dropped, the rest joined into open subpaths (or kept closed when uncut).
fn outline_of(parts: &[Vec<Seg>]) -> Option<Path> {
    let all_edges: Vec<_> = parts.iter().map(|p| edges(p)).collect();
    let polygons: Vec<Vec<P>> = all_edges
        .iter()
        .map(|e| e.iter().map(|e| e.0).collect())
        .collect();
    // Cut parameters per part, per segment.
    let mut cuts: Vec<Vec<Vec<f64>>> = parts.iter().map(|p| vec![Vec::new(); p.len()]).collect();
    let boxes: Vec<Vec<(P, P)>> = parts
        .iter()
        .map(|p| p.iter().map(Seg::bounds).collect())
        .collect();
    let overlap =
        |a: (P, P), b: (P, P)| a.0.0 <= b.1.0 && b.0.0 <= a.1.0 && a.0.1 <= b.1.1 && b.0.1 <= a.1.1;
    // Each segment's run of edges (edges come in segment order).
    let runs: Vec<Vec<std::ops::Range<usize>>> = all_edges
        .iter()
        .zip(parts)
        .map(|(edges, part)| {
            (0..part.len())
                .map(|si| {
                    let from = edges.partition_point(|e| e.2 < si);
                    from..edges.partition_point(|e| e.2 <= si)
                })
                .collect()
        })
        .collect();
    for i in 0..parts.len() {
        for j in i + 1..parts.len() {
            for si in 0..parts[i].len() {
                for sj in 0..parts[j].len() {
                    if !overlap(boxes[i][si], boxes[j][sj]) {
                        continue;
                    }
                    for &(p, p2, _, a0, a1) in &all_edges[i][runs[i][si].clone()] {
                        let r = (p2.0 - p.0, p2.1 - p.1);
                        for &(q, q2, _, b0, b1) in &all_edges[j][runs[j][sj].clone()] {
                            let s = (q2.0 - q.0, q2.1 - q.1);
                            let denom = r.0 * s.1 - r.1 * s.0;
                            if denom.abs() < 1e-12 {
                                continue;
                            }
                            let qp = (q.0 - p.0, q.1 - p.1);
                            let t = (qp.0 * s.1 - qp.1 * s.0) / denom;
                            let u = (qp.0 * r.1 - qp.1 * r.0) / denom;
                            if (0.0..1.0).contains(&t) && (0.0..1.0).contains(&u) {
                                cuts[i][si].push(a0 + (a1 - a0) * t);
                                cuts[j][sj].push(b0 + (b1 - b0) * u);
                            }
                        }
                    }
                }
            }
        }
    }
    let mut pb = PathBuilder::new();
    for (i, part) in parts.iter().enumerate() {
        // The part's pieces in order, each marked kept or not.
        let mut pieces: Vec<(Seg, bool)> = Vec::new();
        for (si, seg) in part.iter().enumerate() {
            let mut ts = cuts[i][si].clone();
            ts.sort_by(|a, b| a.total_cmp(b));
            let mut rest = *seg;
            let mut done = 0.0;
            let mut subs = Vec::new();
            for t in ts {
                if t <= done || t >= 1.0 {
                    continue;
                }
                let (left, right) = rest.split((t - done) / (1.0 - done));
                subs.push(left);
                rest = right;
                done = t;
            }
            subs.push(rest);
            for sub in subs {
                let mid = sub.at(0.5);
                let buried = polygons
                    .iter()
                    .enumerate()
                    .any(|(k, poly)| k != i && winding(poly, mid) != 0);
                pieces.push((sub, !buried));
            }
        }
        match pieces.iter().position(|&(_, kept)| !kept) {
            None => push_segs(&mut pb, part, true),
            Some(first_dropped) => {
                // Start right after a dropped piece, so no kept run wraps around the end.
                pieces.rotate_left(first_dropped);
                let mut run: Vec<Seg> = Vec::new();
                for (seg, kept) in pieces {
                    if kept {
                        run.push(seg);
                    } else if !run.is_empty() {
                        push_segs(&mut pb, &run, false);
                        run.clear();
                    }
                }
                if !run.is_empty() {
                    push_segs(&mut pb, &run, false);
                }
            }
        }
    }
    pb.finish()
}

fn push_segs(pb: &mut PathBuilder, segs: &[Seg], close: bool) {
    let f = |p: P| (p.0 as f32, p.1 as f32);
    let Some(first) = segs.first() else {
        return;
    };
    let (x, y) = f(first.start());
    pb.move_to(x, y);
    for s in segs {
        match *s {
            Seg::Line(_, b) => {
                let (x, y) = f(b);
                pb.line_to(x, y);
            }
            Seg::Quad(_, b, c) => {
                let ((bx, by), (x, y)) = (f(b), f(c));
                pb.quad_to(bx, by, x, y);
            }
            Seg::Cubic(_, b, c, d) => {
                let ((bx, by), (cx, cy), (x, y)) = (f(b), f(c), f(d));
                pb.cubic_to(bx, by, cx, cy, x, y);
            }
        }
    }
    if close {
        pb.close();
    }
}
