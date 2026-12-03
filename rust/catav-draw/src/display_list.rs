//! The retained display list every renderer builds and the rasterizer paints: a tree of groups
//! and shapes in canvas units (200 × 172, y down), mirroring the Core Animation layer trees of
//! `CatKit/Render`. A `CALayer` group becomes a [`Node::Group`], a `CAShapeLayer` a
//! [`Node::Shape`], a `CAGradientLayer` a shape filling its frame with a [`Paint::Linear`], and a
//! `CATextLayer` a [`Node::Text`].
//!
//! What `CALayer.render(in:)` does with them (the parity reference, pinned in
//! `tests/primitives.rs`):
//! - group opacity is honoured: a group's subtree, and a shape's fill + stroke, are composited
//!   before the opacity applies (map §8.6);
//! - `zPosition` is ignored: siblings draw in sublayer order, so renderers emit children in
//!   sublayer order and never sort by z (map §8.7);
//! - shadows come from the drawn content, never from `shadowPath` (`tests/shadows.rs`), so a
//!   parity render emits every [`Shadow`] with `path: None`, and a layer that draws nothing
//!   (the keyboard's ground shadows) casts none.

use crate::color::RGBA;
use catav_core::geom::{Point, Rect, Vector};
use std::fmt;
use std::ops::Deref;
use std::sync::Arc;
pub use tiny_skia::{Path, Transform};

/// A part of the list shared between frames: a group's children, a mask's nodes, a path. A
/// renderer that draws a part as it did last frame hands back the same one, so cloning it is a
/// count and comparing it with itself a pointer check: the layer differ skips an unchanged
/// subtree at once, and the last frame's list costs nothing to drop. Equality is still by value,
/// so two parts built apart compare as before, node by node.
pub struct Shared<T>(Arc<T>);

/// A group's children, or a mask's nodes.
pub type Nodes = Shared<Vec<Node>>;

impl<T> Shared<T> {
    pub fn new(value: T) -> Shared<T> {
        Shared(Arc::new(value))
    }

    /// Whether `a` and `b` are the same part (not only equal ones).
    pub fn ptr_eq(a: &Shared<T>, b: &Shared<T>) -> bool {
        Arc::ptr_eq(&a.0, &b.0)
    }
}

impl<T: Clone> Shared<T> {
    /// The value to change, copied first if another list shares it.
    pub fn make_mut(&mut self) -> &mut T {
        Arc::make_mut(&mut self.0)
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(Arc::clone(&self.0))
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: PartialEq> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Shared::ptr_eq(self, other) || *self.0 == *other.0
    }
}

impl<T: fmt::Debug> fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<T> From<T> for Shared<T> {
    fn from(value: T) -> Shared<T> {
        Shared::new(value)
    }
}

impl<'a> IntoIterator for &'a Nodes {
    type Item = &'a Node;
    type IntoIter = std::slice::Iter<'a, Node>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl FromIterator<Node> for Nodes {
    fn from_iter<I: IntoIterator<Item = Node>>(iter: I) -> Nodes {
        Shared::new(iter.into_iter().collect())
    }
}

/// A node's stable name: the layer it stands for, with an index where one name repeats (keys,
/// flakes, kernels). Phase 3's Core Animation backend and the static cache key on it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct NodeId(pub &'static str, pub u32);

impl NodeId {
    pub const fn new(name: &'static str) -> NodeId {
        NodeId(name, 0)
    }

    pub const fn indexed(name: &'static str, index: u32) -> NodeId {
        NodeId(name, index)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub enum Node {
    /// A `CALayer` with sublayers. `transform` maps the children into the parent's space (the
    /// layer's anchor is the canvas origin, as `LayerKit.configure` sets it). `opacity`, `mask`
    /// and `shadow` apply to the composited subtree.
    ///
    /// `is_static` is a hint that the subtree usually comes back the same from frame to frame,
    /// so a backend may keep what it drew of it. It is **not** a promise that it never changes:
    /// a key cap redraws when it is pressed, lit or fading back, and a garland bulb's glow
    /// changes its opacity as it twinkles. The contract, as [`crate::raster::Cache`] keeps it:
    /// - what was drawn of a static subtree may be reused only for an **equal** subtree (every
    ///   node, color, path, shadow and text run compared), under the same device transform and
    ///   into a layer of the same size; anything else draws it again;
    /// - the one difference allowed is the static group's **own opacity**, when it has no
    ///   shadow: the kept drawing is made opaque and composited at whatever opacity the group
    ///   has now. A shadowed group's opacity is part of what is compared, since it applies to
    ///   its shadow and its content apart.
    ///
    /// So a backend that retains layers (phase 3's Core Animation) must still compare each
    /// frame's static subtree with what it holds and update it when it differs; it may not
    /// rasterize a static subtree once and keep it.
    ///
    /// `animation` is one Core Animation runs off the layer tree (`RenderOptions::core_animation`):
    /// `transform` and `opacity` are then the model values, what the layer shows outside it. The
    /// rasterizer draws the model values and ignores it.
    Group {
        id: NodeId,
        transform: Transform,
        opacity: f32,
        mask: Option<Mask>,
        shadow: Option<Shadow>,
        children: Nodes,
        is_static: bool,
        animation: Option<Animation>,
    },
    /// A `CAShapeLayer`: the path filled (non-zero), then stroked on top.
    Shape {
        id: NodeId,
        path: Shared<Path>,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    },
    /// A `CATextLayer`.
    Text(TextRun),
}

#[derive(Clone, PartialEq, Debug)]
pub enum Paint {
    Solid(RGBA),
    /// A `CAGradientLayer` (axial). `start` and `end` are in the unit space of `unit_frame`, the
    /// layer's frame in the node's coordinates: (0, 0) is its top-left corner and (1, 1) its
    /// bottom-right, so on a non-square frame the isolines are not perpendicular to start→end.
    /// Colors are interpolated unpremultiplied and padded past both ends.
    Linear {
        start: Point,
        end: Point,
        stops: Vec<(f32, RGBA)>,
        unit_frame: Rect,
    },
}

impl Paint {
    /// A `CAGradientLayer`'s paint: `colors` at `locations`, or spread evenly when there are
    /// none (as `locations = nil` does). A color past the end of `locations` is placed where
    /// the even spread would put it.
    pub fn linear(
        start: Point,
        end: Point,
        colors: &[RGBA],
        locations: Option<&[f32]>,
        unit_frame: Rect,
    ) -> Paint {
        let n = colors.len();
        let stops = colors
            .iter()
            .enumerate()
            .map(|(i, &c)| {
                let spread = if n > 1 {
                    i as f32 / (n - 1) as f32
                } else {
                    0.0
                };
                let at = locations.and_then(|l| l.get(i).copied()).unwrap_or(spread);
                (at, c)
            })
            .collect();
        Paint::Linear {
            start,
            end,
            stops,
            unit_frame,
        }
    }
}

/// A `CAShapeLayer` stroke. Caps and joins are always round (`LayerKit.shape`); `dash` is
/// `lineDashPattern` in canvas units, phase 0.
#[derive(Clone, PartialEq, Debug)]
pub struct Stroke {
    pub width: f32,
    pub color: RGBA,
    pub dash: Option<Vec<f32>>,
}

/// A `CAAnimationGroup` on a group's layer, which the render server runs on its own: keyframes
/// of the layer's `transform` and `opacity` over `duration` seconds from `began`, on the session's
/// clock (`CatSession::now`). Between keys the values are linear (`calculationMode` linear, no
/// per-key timing functions); `ease_out` puts `CAMediaTimingFunction(name: .easeOut)` over the
/// whole group, else it runs linearly. An empty key list animates nothing. Outside the animation
/// (before `began`, after its end) the layer shows its model values, the group's own.
#[derive(Clone, PartialEq, Debug)]
pub struct Animation {
    pub began: f64,
    pub duration: f64,
    /// (key time 0 … 1, the group's transform there), key times ascending.
    pub transform_keys: Vec<(f64, Transform)>,
    /// (key time 0 … 1, the group's opacity there), key times ascending.
    pub opacity_keys: Vec<(f64, f32)>,
    pub ease_out: bool,
}

/// A layer's `mask`, in the masked group's coordinates (after its transform).
#[derive(Clone, PartialEq, Debug)]
pub enum Mask {
    /// The alpha of the rendered nodes (`CALayer.mask`).
    Shapes(Nodes),
}

/// A layer's shadow (`shadowColor`, `shadowOpacity`, `shadowRadius`, `shadowOffset`,
/// `shadowPath`), on the group that holds the layer's content. With no `path`, the shadow comes
/// from the content's alpha (fill and stroke, and any sublayers); with one, from that path
/// filled. `radius` and `offset` are in the group's coordinates (canvas units); the rasterizer
/// takes them to base space as Core Graphics does (`raster::blur`).
///
/// `render(in:)` ignores `shadowPath` and always casts from the content, which is what the
/// parity renderers reproduce with `path: None`. On screen Core Animation uses the path: that's
/// what `path` keeps, for phase 3 to decide.
#[derive(Clone, PartialEq, Debug)]
pub struct Shadow {
    pub color: RGBA,
    pub opacity: f32,
    pub radius: f32,
    pub offset: Vector,
    pub path: Option<Shared<Path>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FontKind {
    /// `NSFont.systemFont` (SF).
    System,
    /// SF Rounded.
    Rounded,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// A `CATextLayer`'s string on one line, laid out in `frame` (the layer's frame, canvas units)
/// at `size` points of `font` at `weight` (an `NSFont.Weight`: medium 0.23, semibold 0.3, bold
/// 0.4). `upright` is `LayerKit.upright`: the layer is flipped about the frame's center to read
/// upright in the y-down canvas. Layout: `raster::text`.
///
/// A pop-up's run holds typed text, so `Debug` never prints the string (`<redacted>`).
#[derive(Clone, PartialEq)]
pub struct TextRun {
    pub id: NodeId,
    pub text: String,
    pub font: FontKind,
    pub size: f32,
    pub weight: f32,
    pub color: RGBA,
    pub frame: Rect,
    pub align: Align,
    pub upright: bool,
}

impl fmt::Debug for TextRun {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextRun")
            .field("id", &self.id)
            .field("text", &format_args!("<redacted>"))
            .field("font", &self.font)
            .field("size", &self.size)
            .field("weight", &self.weight)
            .field("color", &self.color)
            .field("frame", &self.frame)
            .field("align", &self.align)
            .field("upright", &self.upright)
            .finish()
    }
}

#[derive(Clone, Debug)]
pub struct DisplayList {
    pub root: Node,
}

impl DisplayList {
    /// Where text is drawn, for the parity mask (text is excluded from the metric): the frame of
    /// every non-empty run that isn't under a zero opacity, through its groups' transforms and
    /// `base`, as the bounding rect in pixels. Masks are not looked into.
    pub fn text_rects(&self, base: Transform) -> Vec<Rect> {
        let mut out = Vec::new();
        collect_text_rects(&self.root, base, &mut out);
        out
    }
}

fn collect_text_rects(node: &Node, ts: Transform, out: &mut Vec<Rect>) {
    match node {
        Node::Group {
            transform,
            opacity,
            children,
            ..
        } => {
            // NaN draws nothing either.
            if opacity.is_nan() || *opacity <= 0.0 {
                return;
            }
            let ts = ts.pre_concat(*transform);
            for c in children {
                collect_text_rects(c, ts, out);
            }
        }
        Node::Shape { .. } => {}
        Node::Text(run) => {
            if run.text.is_empty() {
                return;
            }
            let f = run.frame.standardized();
            let mut corners = [
                tiny_skia::Point::from_xy(f.min_x() as f32, f.min_y() as f32),
                tiny_skia::Point::from_xy(f.max_x() as f32, f.min_y() as f32),
                tiny_skia::Point::from_xy(f.min_x() as f32, f.max_y() as f32),
                tiny_skia::Point::from_xy(f.max_x() as f32, f.max_y() as f32),
            ];
            ts.map_points(&mut corners);
            let (mut x0, mut y0) = (f64::INFINITY, f64::INFINITY);
            let (mut x1, mut y1) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
            for p in corners {
                let (x, y) = (p.x as f64, p.y as f64);
                x0 = catav_core::math::min(x0, x);
                y0 = catav_core::math::min(y0, y);
                x1 = catav_core::math::max(x1, x);
                y1 = catav_core::math::max(y1, y);
            }
            out.push(Rect::new(x0, y0, x1 - x0, y1 - y0));
        }
    }
}

impl Node {
    /// A plain group: no transform, opaque, unmasked, no shadow, not static, not animated.
    pub fn group(id: NodeId, children: impl Into<Nodes>) -> Node {
        Node::Group {
            id,
            transform: Transform::identity(),
            opacity: 1.0,
            mask: None,
            shadow: None,
            children: children.into(),
            is_static: false,
            animation: None,
        }
    }

    pub fn shape(
        id: NodeId,
        path: impl Into<Shared<Path>>,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    ) -> Node {
        Node::Shape {
            id,
            path: path.into(),
            fill,
            stroke,
        }
    }

    pub fn id(&self) -> NodeId {
        match self {
            Node::Group { id, .. } | Node::Shape { id, .. } => *id,
            Node::Text(run) => run.id,
        }
    }

    /// This group, or a group holding this node under the same id, so the setters below apply
    /// to any node as they do to a layer.
    fn into_group(self) -> Node {
        match self {
            Node::Group { .. } => self,
            other => Node::group(other.id(), vec![other]),
        }
    }

    pub fn with_transform(self, t: Transform) -> Node {
        let mut g = self.into_group();
        if let Node::Group { transform, .. } = &mut g {
            *transform = t;
        }
        g
    }

    pub fn with_opacity(self, o: f32) -> Node {
        let mut g = self.into_group();
        if let Node::Group { opacity, .. } = &mut g {
            *opacity = o;
        }
        g
    }

    pub fn with_mask(self, m: Mask) -> Node {
        let mut g = self.into_group();
        if let Node::Group { mask, .. } = &mut g {
            *mask = Some(m);
        }
        g
    }

    pub fn with_shadow(self, s: Shadow) -> Node {
        let mut g = self.into_group();
        if let Node::Group { shadow, .. } = &mut g {
            *shadow = Some(s);
        }
        g
    }

    pub fn with_animation(self, a: Animation) -> Node {
        let mut g = self.into_group();
        if let Node::Group { animation, .. } = &mut g {
            *animation = Some(a);
        }
        g
    }

    pub fn as_static(self) -> Node {
        let mut g = self.into_group();
        if let Node::Group { is_static, .. } = &mut g {
            *is_static = true;
        }
        g
    }
}

/// `CATransform3DMakeTranslation(dx, dy, 0)`.
pub fn make_translation(dx: f64, dy: f64) -> Transform {
    Transform::from_translate(dx as f32, dy as f32)
}

/// `CATransform3DMakeScale(sx, sy, 1)`.
pub fn make_scale(sx: f64, sy: f64) -> Transform {
    Transform::from_scale(sx as f32, sy as f32)
}

/// `CATransform3DMakeRotation(angle, 0, 0, 1)`: +x turns toward +y.
pub fn make_rotation(angle: f64) -> Transform {
    let (s, c) = (angle.sin() as f32, angle.cos() as f32);
    Transform::from_row(c, s, -s, c, 0.0, 0.0)
}

/// `CATransform3DConcat(a, b)`: `a` applies first, then `b`.
pub fn concat(a: Transform, b: Transform) -> Transform {
    a.post_concat(b)
}
