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
//!   sublayer order and never sort by z (map §8.7).

use crate::color::RGBA;
use catav_core::geom::{Point, Rect, Vector};
pub use tiny_skia::{Path, Transform};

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

#[derive(Clone, Debug)]
pub enum Node {
    /// A `CALayer` with sublayers. `transform` maps the children into the parent's space (the
    /// layer's anchor is the canvas origin, as `LayerKit.configure` sets it). `opacity`, `mask`
    /// and `shadow` apply to the composited subtree. `is_static` marks a subtree that never
    /// changes between frames, for the raster cache (Task 10).
    Group {
        id: NodeId,
        transform: Transform,
        opacity: f32,
        mask: Option<Mask>,
        shadow: Option<Shadow>,
        children: Vec<Node>,
        is_static: bool,
    },
    /// A `CAShapeLayer`: the path filled (non-zero), then stroked on top.
    Shape {
        id: NodeId,
        path: Path,
        fill: Option<Paint>,
        stroke: Option<Stroke>,
    },
    /// A `CATextLayer`. Drawn from Task 4; skipped until then.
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
    /// none (as `locations = nil` does).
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
                let at = match locations {
                    Some(l) => l[i],
                    None if n > 1 => i as f32 / (n - 1) as f32,
                    None => 0.0,
                };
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

/// A layer's `mask`, in the masked group's coordinates (after its transform).
#[derive(Clone, Debug)]
pub enum Mask {
    /// The alpha of the rendered nodes (`CALayer.mask`).
    Shapes(Vec<Node>),
}

/// A layer's shadow (`shadowColor`, `shadowOpacity`, `shadowRadius`, `shadowOffset`,
/// `shadowPath`). With no `path`, the shadow comes from the content's alpha. Drawn from Task 4.
#[derive(Clone, Debug)]
pub struct Shadow {
    pub color: RGBA,
    pub opacity: f32,
    pub radius: f32,
    pub offset: Vector,
    pub path: Option<Path>,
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

/// A `CATextLayer`'s string, laid out in `frame` (canvas units). `upright` is `LayerKit.upright`:
/// the run is flipped to read upright in the y-down canvas. Drawn from Task 4.
#[derive(Clone, PartialEq, Debug)]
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

#[derive(Clone, Debug)]
pub struct DisplayList {
    pub root: Node,
}

impl Node {
    /// A plain group: no transform, opaque, unmasked, no shadow, not static.
    pub fn group(id: NodeId, children: Vec<Node>) -> Node {
        Node::Group {
            id,
            transform: Transform::identity(),
            opacity: 1.0,
            mask: None,
            shadow: None,
            children,
            is_static: false,
        }
    }

    pub fn shape(id: NodeId, path: Path, fill: Option<Paint>, stroke: Option<Stroke>) -> Node {
        Node::Shape {
            id,
            path,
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
