//! Display lists diffed into the op stream a retained-layer executor applies: the Mac's
//! `LayerExecutor` (`MacShell/Render`) turns it into a `CALayer` tree, one stream per displayed
//! frame. The wire format is the plan's "Op stream" contract
//! (`docs/superpowers/plans/2026-12-03-mac-on-rust.md`):
//!
//! - **Frame:** a [`FORMAT_VERSION`] byte, then ops, each `[code u8][handle u32][payload]`,
//!   little-endian, the last one `EndFrame` (handle 0). An unchanged frame is an empty stream.
//! - **Handles:** 0 is the executor's canvas layer, which holds the list's root. [`LayerDiff`]
//!   issues the others from 1 and never reuses one.
//! - **Ops** (codes 0–12): `EndFrame`, `Create` (a [`LayerKind`]), `Remove`, `Children`, `Mask`,
//!   `Transform`, `Opacity`, `Path`, `Fill`, `Stroke`, `Gradient`, `Shadow`, `Text`, as [`Op`]
//!   lists them. An absent fill, stroke or shadow is its `has` byte 0 with nothing after it.
//! - **Values:** colors are the display list's straight-alpha sRGB [`RGBA`] as 4 × f32; points are
//!   f32 pairs; frames are standardized rects as `x y width height`; a font is 0 system,
//!   1 rounded; an alignment 0 left, 1 center, 2 right.
//!
//! What the diff keeps (the "Identity" of `docs/superpowers/notes/2026-12-03-mac-backend-study.md`
//! §4):
//! - a child's key is `(NodeId, occurrence among earlier siblings with that id)` within its
//!   parent, and a mask's nodes are keyed apart from the children. Wrapper groups share their
//!   child's id one level deeper, and repeats under one parent differ by occurrence;
//! - an equal subtree is skipped whole, by comparison: `is_static` is only a hint
//!   ([`Node::Group`]);
//! - a change of layer kind (`Solid` ↔ `Linear` is `CAShapeLayer` ↔ `CAGradientLayer`) is a
//!   `Remove` and a `Create` under a new handle;
//! - `Children` is sent only when a parent's child handles changed: a key came, went or moved,
//!   or a child was re-created.
//!
//! [`OpTree`] is the reference executor: what a backend must do with each op, checked against
//! the list it should hold. Pop-up text is typed characters, so [`Op`]'s `Debug` prints
//! `<redacted>` for a `Text` op's string.

use crate::color::RGBA;
use crate::display_list::{
    Align, DisplayList, FontKind, Mask, Node, NodeId, Paint, Shadow, Stroke, TextRun,
};
use catav_core::geom::Rect;
use std::collections::{HashMap, HashSet};
use std::fmt;
use tiny_skia::{Path, PathSegment, Transform};

/// The first byte of every non-empty stream.
pub const FORMAT_VERSION: u8 = 1;

/// The executor's canvas layer: it holds the list's root, and takes no op but `Children`.
const CANVAS: u32 = 0;

mod code {
    pub const END_FRAME: u8 = 0;
    pub const CREATE: u8 = 1;
    pub const REMOVE: u8 = 2;
    pub const CHILDREN: u8 = 3;
    pub const MASK: u8 = 4;
    pub const TRANSFORM: u8 = 5;
    pub const OPACITY: u8 = 6;
    pub const PATH: u8 = 7;
    pub const FILL: u8 = 8;
    pub const STROKE: u8 = 9;
    pub const GRADIENT: u8 = 10;
    pub const SHADOW: u8 = 11;
    pub const TEXT: u8 = 12;
}

/// What a handle stands for: a `CALayer` (a group, or a mask's container), a `CAShapeLayer`,
/// a `CAGradientLayer` or a `CATextLayer`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum LayerKind {
    Group = 0,
    Shape = 1,
    Gradient = 2,
    Text = 3,
}

impl LayerKind {
    /// The layer a node becomes: a shape filled with a [`Paint::Linear`] is a gradient layer.
    pub fn of(node: &Node) -> LayerKind {
        match node {
            Node::Group { .. } => LayerKind::Group,
            Node::Shape {
                fill: Some(Paint::Linear { .. }),
                ..
            } => LayerKind::Gradient,
            Node::Shape { .. } => LayerKind::Shape,
            Node::Text(_) => LayerKind::Text,
        }
    }

    fn from_byte(b: u8) -> Option<LayerKind> {
        Some(match b {
            0 => LayerKind::Group,
            1 => LayerKind::Shape,
            2 => LayerKind::Gradient,
            3 => LayerKind::Text,
            _ => return None,
        })
    }
}

/// One decoded op. Colors are straight-alpha sRGB `[r, g, b, a]`; frames `[x, y, width, height]`.
#[derive(Clone, PartialEq, Debug)]
pub enum Op {
    EndFrame,
    Create {
        handle: u32,
        kind: LayerKind,
    },
    /// The layer and its handle go (its sublayers and mask are removed by their own ops).
    Remove {
        handle: u32,
    },
    /// The group's sublayers, in drawing order.
    Children {
        handle: u32,
        children: Vec<u32>,
    },
    /// The group's mask: a container group's handle, or 0 for none.
    Mask {
        handle: u32,
        container: u32,
    },
    Transform {
        handle: u32,
        transform: Transform,
    },
    Opacity {
        handle: u32,
        opacity: f32,
    },
    Path {
        handle: u32,
        path: Vec<PathSegment>,
    },
    Fill {
        handle: u32,
        color: Option<[f32; 4]>,
    },
    Stroke {
        handle: u32,
        stroke: Option<OpStroke>,
    },
    Gradient {
        handle: u32,
        gradient: OpGradient,
    },
    Shadow {
        handle: u32,
        shadow: Option<OpShadow>,
    },
    Text {
        handle: u32,
        text: OpText,
    },
}

impl Op {
    /// The layer the op is for (0 for `EndFrame`).
    pub fn handle(&self) -> u32 {
        match self {
            Op::EndFrame => CANVAS,
            Op::Create { handle, .. }
            | Op::Remove { handle }
            | Op::Children { handle, .. }
            | Op::Mask { handle, .. }
            | Op::Transform { handle, .. }
            | Op::Opacity { handle, .. }
            | Op::Path { handle, .. }
            | Op::Fill { handle, .. }
            | Op::Stroke { handle, .. }
            | Op::Gradient { handle, .. }
            | Op::Shadow { handle, .. }
            | Op::Text { handle, .. } => *handle,
        }
    }

    fn code(&self) -> u8 {
        match self {
            Op::EndFrame => code::END_FRAME,
            Op::Create { .. } => code::CREATE,
            Op::Remove { .. } => code::REMOVE,
            Op::Children { .. } => code::CHILDREN,
            Op::Mask { .. } => code::MASK,
            Op::Transform { .. } => code::TRANSFORM,
            Op::Opacity { .. } => code::OPACITY,
            Op::Path { .. } => code::PATH,
            Op::Fill { .. } => code::FILL,
            Op::Stroke { .. } => code::STROKE,
            Op::Gradient { .. } => code::GRADIENT,
            Op::Shadow { .. } => code::SHADOW,
            Op::Text { .. } => code::TEXT,
        }
    }
}

/// A [`Stroke`]: `dash` is empty for a solid line.
#[derive(Clone, PartialEq, Debug)]
pub struct OpStroke {
    pub width: f32,
    pub color: [f32; 4],
    pub dash: Vec<f32>,
}

/// A [`Paint::Linear`]: `start` and `end` in the unit space of `frame`, the layer's frame.
#[derive(Clone, PartialEq, Debug)]
pub struct OpGradient {
    pub start: [f32; 2],
    pub end: [f32; 2],
    /// Each stop's color and location.
    pub stops: Vec<([f32; 4], f32)>,
    pub frame: [f32; 4],
}

/// A [`Shadow`].
#[derive(Clone, PartialEq, Debug)]
pub struct OpShadow {
    pub color: [f32; 4],
    pub opacity: f32,
    pub radius: f32,
    pub offset: [f32; 2],
    pub path: Option<Vec<PathSegment>>,
}

/// A [`TextRun`]. A pop-up's string is typed text, so `Debug` never prints it (`<redacted>`).
#[derive(Clone, PartialEq)]
pub struct OpText {
    pub text: String,
    pub font: FontKind,
    pub size: f32,
    pub weight: f32,
    pub color: [f32; 4],
    pub frame: [f32; 4],
    pub align: Align,
    pub upright: bool,
}

impl fmt::Debug for OpText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OpText")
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

// The display list's values as the stream carries them.

fn rgba(c: RGBA) -> [f32; 4] {
    [c.r as f32, c.g as f32, c.b as f32, c.a as f32]
}

fn frame(r: Rect) -> [f32; 4] {
    let r = r.standardized();
    [
        r.min_x() as f32,
        r.min_y() as f32,
        r.width() as f32,
        r.height() as f32,
    ]
}

fn font_byte(f: FontKind) -> u8 {
    match f {
        FontKind::System => 0,
        FontKind::Rounded => 1,
    }
}

fn align_byte(a: Align) -> u8 {
    match a {
        Align::Left => 0,
        Align::Center => 1,
        Align::Right => 2,
    }
}

impl OpStroke {
    fn of(s: &Stroke) -> OpStroke {
        OpStroke {
            width: s.width,
            color: rgba(s.color),
            dash: s.dash.clone().unwrap_or_default(),
        }
    }
}

impl OpShadow {
    fn of(s: &Shadow) -> OpShadow {
        OpShadow {
            color: rgba(s.color),
            opacity: s.opacity,
            radius: s.radius,
            offset: [s.offset.dx as f32, s.offset.dy as f32],
            path: s.path.as_ref().map(|p| p.segments().collect()),
        }
    }
}

impl OpText {
    fn of(run: &TextRun) -> OpText {
        OpText {
            text: run.text.clone(),
            font: run.font,
            size: run.size,
            weight: run.weight,
            color: rgba(run.color),
            frame: frame(run.frame),
            align: run.align,
            upright: run.upright,
        }
    }
}

impl OpGradient {
    fn of(paint: &Paint) -> Option<OpGradient> {
        let Paint::Linear {
            start,
            end,
            stops,
            unit_frame,
        } = paint
        else {
            return None;
        };
        Some(OpGradient {
            start: [start.x as f32, start.y as f32],
            end: [end.x as f32, end.y as f32],
            stops: stops.iter().map(|&(at, c)| (rgba(c), at)).collect(),
            frame: frame(*unit_frame),
        })
    }
}

// The differ.

/// What the executor holds for one node: its handle, its children's layers in order, and its
/// mask's container (a group whose children are the mask's nodes).
struct Layer {
    handle: u32,
    children: Vec<Layer>,
    mask: Option<Box<Layer>>,
}

/// Diffs each frame's display list against the last one into the ops that bring the executor's
/// layer tree from one to the other.
///
/// A new layer starts as a fresh `CALayer`: identity transform, opacity 1, no shadow, mask or
/// sublayers. A group gets the properties that differ from those; a shape always gets its
/// `Path`, `Fill` and `Stroke`, a gradient its `Gradient` and a text layer its `Text`.
pub struct LayerDiff {
    /// The last list's root, as the executor holds it (none before the first frame and after a
    /// reset), and its layers. Kept as the canvas's child list, so the root is keyed like any
    /// child.
    previous: Vec<Node>,
    layers: Vec<Layer>,
    /// The last handle issued.
    last_handle: u32,
}

impl Default for LayerDiff {
    fn default() -> Self {
        LayerDiff::new()
    }
}

impl LayerDiff {
    pub fn new() -> LayerDiff {
        LayerDiff {
            previous: vec![],
            layers: vec![],
            last_handle: 0,
        }
    }

    /// The ops that turn the last frame's tree into `list`'s, into `out` (cleared first). Empty
    /// when nothing changed.
    pub fn ops(&mut self, list: &DisplayList, out: &mut Vec<u8>) {
        out.clear();
        out.push(FORMAT_VERSION);
        let mut pass = Pass {
            last_handle: &mut self.last_handle,
            out: Writer(out),
        };
        pass.sync_list(
            CANVAS,
            &mut self.previous,
            &mut self.layers,
            std::slice::from_ref(&list.root),
        );
        if out.len() == 1 {
            out.clear();
        } else {
            Writer(out).op(code::END_FRAME, CANVAS);
        }
    }

    /// Forgets every layer: the next ops create the whole tree again, under new handles, for an
    /// executor that starts empty (a new canvas, or one whose layers were dropped).
    pub fn reset(&mut self) {
        self.previous.clear();
        self.layers.clear();
    }
}

/// One frame's diff: the handle counter and the stream being written.
struct Pass<'a> {
    last_handle: &'a mut u32,
    out: Writer<'a>,
}

impl Pass<'_> {
    fn issue(&mut self) -> u32 {
        // At the cat's churn (about one layer a frame) u32 lasts years.
        *self.last_handle += 1;
        *self.last_handle
    }

    /// Brings `old` (and `layers`, its layers), the children of `parent`, to `new`, and sends
    /// `Children` when the handles changed.
    fn sync_list(
        &mut self,
        parent: u32,
        old: &mut Vec<Node>,
        layers: &mut Vec<Layer>,
        new: &[Node],
    ) {
        let same_keys =
            old.len() == new.len() && old.iter().zip(new).all(|(o, n)| o.id() == n.id());
        let mut changed = false;
        if same_keys {
            for ((o, layer), n) in old.iter_mut().zip(layers.iter_mut()).zip(new) {
                changed |= self.sync(o, layer, n);
            }
        } else {
            changed = true;
            let mut by_key: HashMap<(NodeId, u32), (usize, Node, Layer)> = keys(old)
                .into_iter()
                .zip(old.drain(..).zip(layers.drain(..)).enumerate())
                .map(|(key, (i, (o, layer)))| (key, (i, o, layer)))
                .collect();
            for (key, n) in keys(new).into_iter().zip(new) {
                match by_key.remove(&key) {
                    Some((_, mut o, mut layer)) => {
                        self.sync(&mut o, &mut layer, n);
                        old.push(o);
                        layers.push(layer);
                    }
                    None => {
                        layers.push(self.create(n));
                        old.push(n.clone());
                    }
                }
            }
            // Removed in their old order, so the stream doesn't depend on the map's.
            let mut gone: Vec<(usize, Node, Layer)> = by_key.into_values().collect();
            gone.sort_by_key(|g| g.0);
            for (_, _, layer) in &gone {
                self.remove(layer);
            }
        }
        if changed {
            self.out.children(parent, layers);
        }
    }

    /// Brings `old` and its `layer` to `new` (same key). True when the layer was re-created
    /// under a new handle.
    fn sync(&mut self, old: &mut Node, layer: &mut Layer, new: &Node) -> bool {
        if *old == *new {
            return false;
        }
        if LayerKind::of(old) != LayerKind::of(new) {
            self.remove(layer);
            *layer = self.create(new);
            *old = new.clone();
            return true;
        }
        let h = layer.handle;
        match (old, new) {
            (
                Node::Group {
                    transform: old_transform,
                    opacity: old_opacity,
                    shadow: old_shadow,
                    mask: old_mask,
                    children: old_children,
                    is_static: old_static,
                    ..
                },
                Node::Group {
                    transform,
                    opacity,
                    shadow,
                    mask,
                    children,
                    is_static,
                    ..
                },
            ) => {
                if old_transform != transform {
                    self.out.transform(h, transform);
                    *old_transform = *transform;
                }
                if old_opacity != opacity {
                    self.out.opacity(h, *opacity);
                    *old_opacity = *opacity;
                }
                if old_shadow != shadow {
                    self.out.shadow(h, shadow.as_ref());
                    old_shadow.clone_from(shadow);
                }
                *old_static = *is_static;
                self.sync_list(h, old_children, &mut layer.children, children);
                self.sync_mask(h, old_mask, &mut layer.mask, mask);
            }
            (old, new) => {
                self.leaf(h, Some(&*old), new);
                *old = new.clone();
            }
        }
        false
    }

    fn sync_mask(
        &mut self,
        h: u32,
        old: &mut Option<Mask>,
        layer: &mut Option<Box<Layer>>,
        new: &Option<Mask>,
    ) {
        match (old.as_mut(), layer.as_mut(), new) {
            (Some(Mask::Shapes(old_nodes)), Some(container), Some(Mask::Shapes(nodes))) => {
                let c = container.handle;
                self.sync_list(c, old_nodes, &mut container.children, nodes);
            }
            (_, Some(container), None) => {
                self.out.mask(h, 0);
                self.remove(container);
                *layer = None;
                *old = None;
            }
            (_, None, Some(Mask::Shapes(nodes))) => {
                *layer = Some(Box::new(self.create_mask(h, nodes)));
                old.clone_from(new);
            }
            _ => {}
        }
    }

    fn create(&mut self, node: &Node) -> Layer {
        let h = self.issue();
        self.out.create(h, LayerKind::of(node));
        let mut layer = Layer {
            handle: h,
            children: vec![],
            mask: None,
        };
        match node {
            Node::Group {
                transform,
                opacity,
                shadow,
                mask,
                children,
                ..
            } => {
                if !transform.is_identity() {
                    self.out.transform(h, transform);
                }
                if *opacity != 1.0 {
                    self.out.opacity(h, *opacity);
                }
                if let Some(s) = shadow {
                    self.out.shadow(h, Some(s));
                }
                layer.children = children.iter().map(|c| self.create(c)).collect();
                if !layer.children.is_empty() {
                    self.out.children(h, &layer.children);
                }
                if let Some(Mask::Shapes(nodes)) = mask {
                    layer.mask = Some(Box::new(self.create_mask(h, nodes)));
                }
            }
            leaf => self.leaf(h, None, leaf),
        }
        layer
    }

    /// A container group holding `nodes`, set as `h`'s mask.
    fn create_mask(&mut self, h: u32, nodes: &[Node]) -> Layer {
        let c = self.issue();
        self.out.create(c, LayerKind::Group);
        let children: Vec<Layer> = nodes.iter().map(|n| self.create(n)).collect();
        if !children.is_empty() {
            self.out.children(c, &children);
        }
        self.out.mask(h, c);
        Layer {
            handle: c,
            children,
            mask: None,
        }
    }

    /// Removes the layer, its sublayers and its mask: every handle in it goes.
    fn remove(&mut self, layer: &Layer) {
        for c in &layer.children {
            self.remove(c);
        }
        if let Some(m) = &layer.mask {
            self.remove(m);
        }
        self.out.op(code::REMOVE, layer.handle);
    }

    /// A shape's, gradient's or text's content: what differs from `old`, or all of it. A
    /// gradient layer gets only its `Gradient`: the renderers give a gradient its frame's rect
    /// as its path and no stroke, which a `CAGradientLayer` fills by itself.
    fn leaf(&mut self, h: u32, old: Option<&Node>, new: &Node) {
        match new {
            Node::Shape {
                fill: Some(paint @ Paint::Linear { .. }),
                ..
            } => {
                let old_fill = match old {
                    Some(Node::Shape { fill, .. }) => fill.as_ref(),
                    _ => None,
                };
                if old_fill != Some(paint) {
                    self.out.gradient(h, paint);
                }
            }
            Node::Shape {
                path, fill, stroke, ..
            } => {
                let (old_path, old_fill, old_stroke) = match old {
                    Some(Node::Shape {
                        path, fill, stroke, ..
                    }) => (Some(path), Some(fill), Some(stroke)),
                    _ => (None, None, None),
                };
                if old_path != Some(path) {
                    self.out.path_op(h, path);
                }
                if old_fill != Some(fill) {
                    self.out.fill(h, fill.as_ref());
                }
                if old_stroke != Some(stroke) {
                    self.out.stroke(h, stroke.as_ref());
                }
            }
            Node::Text(run) => {
                if !matches!(old, Some(Node::Text(o)) if o == run) {
                    self.out.text(h, run);
                }
            }
            // A group's properties are `sync`'s and `create`'s.
            Node::Group { .. } => {}
        }
    }
}

/// Each node's key within its list: its id and how many earlier siblings have that id.
fn keys(list: &[Node]) -> Vec<(NodeId, u32)> {
    let mut seen: HashMap<NodeId, u32> = HashMap::new();
    list.iter()
        .map(|n| {
            let id = n.id();
            let occurrence = seen.entry(id).or_insert(0);
            *occurrence += 1;
            (id, *occurrence - 1)
        })
        .collect()
}

/// The stream's encoder.
struct Writer<'a>(&'a mut Vec<u8>);

impl Writer<'_> {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }

    fn f32s(&mut self, vs: &[f32]) {
        for &v in vs {
            self.f32(v);
        }
    }

    fn op(&mut self, code: u8, handle: u32) {
        self.u8(code);
        self.u32(handle);
    }

    fn path(&mut self, p: &Path) {
        self.u32(p.len() as u32);
        for s in p.segments() {
            match s {
                PathSegment::MoveTo(a) => {
                    self.u8(0);
                    self.f32s(&[a.x, a.y]);
                }
                PathSegment::LineTo(a) => {
                    self.u8(1);
                    self.f32s(&[a.x, a.y]);
                }
                PathSegment::QuadTo(a, b) => {
                    self.u8(2);
                    self.f32s(&[a.x, a.y, b.x, b.y]);
                }
                PathSegment::CubicTo(a, b, c) => {
                    self.u8(3);
                    self.f32s(&[a.x, a.y, b.x, b.y, c.x, c.y]);
                }
                PathSegment::Close => self.u8(4),
            }
        }
    }

    fn create(&mut self, h: u32, kind: LayerKind) {
        self.op(code::CREATE, h);
        self.u8(kind as u8);
    }

    fn children(&mut self, h: u32, children: &[Layer]) {
        self.op(code::CHILDREN, h);
        self.u32(children.len() as u32);
        for c in children {
            self.u32(c.handle);
        }
    }

    fn mask(&mut self, h: u32, container: u32) {
        self.op(code::MASK, h);
        self.u32(container);
    }

    fn transform(&mut self, h: u32, t: &Transform) {
        self.op(code::TRANSFORM, h);
        self.f32s(&[t.sx, t.ky, t.kx, t.sy, t.tx, t.ty]);
    }

    fn opacity(&mut self, h: u32, o: f32) {
        self.op(code::OPACITY, h);
        self.f32(o);
    }

    fn path_op(&mut self, h: u32, p: &Path) {
        self.op(code::PATH, h);
        self.path(p);
    }

    fn fill(&mut self, h: u32, fill: Option<&Paint>) {
        self.op(code::FILL, h);
        match fill {
            Some(Paint::Solid(c)) => {
                self.u8(1);
                self.f32s(&rgba(*c));
            }
            _ => self.u8(0),
        }
    }

    fn stroke(&mut self, h: u32, stroke: Option<&Stroke>) {
        self.op(code::STROKE, h);
        let Some(s) = stroke else {
            self.u8(0);
            return;
        };
        self.u8(1);
        self.f32(s.width);
        self.f32s(&rgba(s.color));
        let dash = s.dash.as_deref().unwrap_or_default();
        self.u32(dash.len() as u32);
        self.f32s(dash);
    }

    fn gradient(&mut self, h: u32, paint: &Paint) {
        let Paint::Linear {
            start,
            end,
            stops,
            unit_frame,
        } = paint
        else {
            return;
        };
        self.op(code::GRADIENT, h);
        self.f32s(&[start.x as f32, start.y as f32, end.x as f32, end.y as f32]);
        self.u32(stops.len() as u32);
        for &(at, c) in stops {
            self.f32s(&rgba(c));
            self.f32(at);
        }
        self.f32s(&frame(*unit_frame));
    }

    fn shadow(&mut self, h: u32, shadow: Option<&Shadow>) {
        self.op(code::SHADOW, h);
        let Some(s) = shadow else {
            self.u8(0);
            return;
        };
        self.u8(1);
        self.f32s(&rgba(s.color));
        self.f32s(&[s.opacity, s.radius, s.offset.dx as f32, s.offset.dy as f32]);
        match &s.path {
            None => self.u8(0),
            Some(p) => {
                self.u8(1);
                self.path(p);
            }
        }
    }

    fn text(&mut self, h: u32, run: &TextRun) {
        self.op(code::TEXT, h);
        self.u32(run.text.len() as u32);
        self.0.extend_from_slice(run.text.as_bytes());
        self.u8(font_byte(run.font));
        self.f32s(&[run.size, run.weight]);
        self.f32s(&rgba(run.color));
        self.f32s(&frame(run.frame));
        self.u8(align_byte(run.align));
        self.u8(run.upright as u8);
    }
}

// Decoding.

/// Why a stream couldn't be decoded, or an op couldn't be applied to an [`OpTree`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DecodeError {
    /// The stream ends inside an op, or before `EndFrame`.
    Truncated,
    /// The stream doesn't start with [`FORMAT_VERSION`].
    Version(u8),
    /// An op code outside the table.
    UnknownOp(u8),
    /// A byte none of its field's values: a layer kind, path tag, font, alignment or flag.
    BadValue { op: u8, value: u8 },
    /// A `Text` string that isn't UTF-8.
    NotUtf8,
    /// Bytes after `EndFrame`.
    TrailingBytes,
    /// An op names a handle that doesn't exist (applying).
    UnknownHandle(u32),
    /// `Create` names a handle that exists (applying).
    HandleInUse(u32),
    /// An op the layer's kind doesn't take: a `Path` on a group, anything but `Children` on the
    /// canvas, the canvas as a child or mask (applying).
    WrongKind { op: u8, handle: u32 },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::Truncated => write!(f, "the stream ends early"),
            DecodeError::Version(v) => write!(f, "format version {v}, not {FORMAT_VERSION}"),
            DecodeError::UnknownOp(c) => write!(f, "unknown op {c}"),
            DecodeError::BadValue { op, value } => write!(f, "op {op}: bad value {value}"),
            DecodeError::NotUtf8 => write!(f, "text that isn't UTF-8"),
            DecodeError::TrailingBytes => write!(f, "bytes after EndFrame"),
            DecodeError::UnknownHandle(h) => write!(f, "unknown handle {h}"),
            DecodeError::HandleInUse(h) => write!(f, "handle {h} already exists"),
            DecodeError::WrongKind { op, handle } => write!(f, "op {op} on handle {handle}"),
        }
    }
}

impl std::error::Error for DecodeError {}

/// One frame's stream as ops, `EndFrame` last; an empty stream is no ops.
pub fn decode(bytes: &[u8]) -> Result<Vec<Op>, DecodeError> {
    if bytes.is_empty() {
        return Ok(vec![]);
    }
    let mut r = Reader { bytes, at: 0 };
    let version = r.u8()?;
    if version != FORMAT_VERSION {
        return Err(DecodeError::Version(version));
    }
    let mut ops = vec![];
    loop {
        let op = r.op()?;
        let end = op == Op::EndFrame;
        ops.push(op);
        if end {
            break;
        }
    }
    if r.at != bytes.len() {
        return Err(DecodeError::TrailingBytes);
    }
    Ok(ops)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], DecodeError> {
        let end = self.at.checked_add(n).ok_or(DecodeError::Truncated)?;
        let out = self.bytes.get(self.at..end).ok_or(DecodeError::Truncated)?;
        self.at = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }

    fn u32(&mut self) -> Result<u32, DecodeError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_bits(self.u32()?))
    }

    fn f32s<const N: usize>(&mut self) -> Result<[f32; N], DecodeError> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.f32()?;
        }
        Ok(out)
    }

    /// A count of items at least `size` bytes each, checked against what's left.
    fn count(&mut self, size: usize) -> Result<usize, DecodeError> {
        let n = self.u32()? as usize;
        if n.saturating_mul(size) > self.bytes.len() - self.at {
            return Err(DecodeError::Truncated);
        }
        Ok(n)
    }

    /// A flag byte: 0 or 1.
    fn flag(&mut self, op: u8) -> Result<bool, DecodeError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            value => Err(DecodeError::BadValue { op, value }),
        }
    }

    fn point(&mut self) -> Result<tiny_skia::Point, DecodeError> {
        let [x, y] = self.f32s()?;
        Ok(tiny_skia::Point::from_xy(x, y))
    }

    fn path(&mut self, op: u8) -> Result<Vec<PathSegment>, DecodeError> {
        let n = self.count(1)?;
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            out.push(match self.u8()? {
                0 => PathSegment::MoveTo(self.point()?),
                1 => PathSegment::LineTo(self.point()?),
                2 => PathSegment::QuadTo(self.point()?, self.point()?),
                3 => PathSegment::CubicTo(self.point()?, self.point()?, self.point()?),
                4 => PathSegment::Close,
                value => return Err(DecodeError::BadValue { op, value }),
            });
        }
        Ok(out)
    }

    fn op(&mut self) -> Result<Op, DecodeError> {
        let op = self.u8()?;
        let handle = self.u32()?;
        Ok(match op {
            code::END_FRAME => Op::EndFrame,
            code::CREATE => {
                let value = self.u8()?;
                let kind =
                    LayerKind::from_byte(value).ok_or(DecodeError::BadValue { op, value })?;
                Op::Create { handle, kind }
            }
            code::REMOVE => Op::Remove { handle },
            code::CHILDREN => {
                let n = self.count(4)?;
                let children = (0..n).map(|_| self.u32()).collect::<Result<_, _>>()?;
                Op::Children { handle, children }
            }
            code::MASK => Op::Mask {
                handle,
                container: self.u32()?,
            },
            code::TRANSFORM => {
                let [sx, ky, kx, sy, tx, ty] = self.f32s()?;
                Op::Transform {
                    handle,
                    transform: Transform::from_row(sx, ky, kx, sy, tx, ty),
                }
            }
            code::OPACITY => Op::Opacity {
                handle,
                opacity: self.f32()?,
            },
            code::PATH => Op::Path {
                handle,
                path: self.path(op)?,
            },
            code::FILL => {
                let color = if self.flag(op)? {
                    Some(self.f32s()?)
                } else {
                    None
                };
                Op::Fill { handle, color }
            }
            code::STROKE => {
                let stroke = if self.flag(op)? {
                    let width = self.f32()?;
                    let color = self.f32s()?;
                    let n = self.count(4)?;
                    let dash = (0..n).map(|_| self.f32()).collect::<Result<_, _>>()?;
                    Some(OpStroke { width, color, dash })
                } else {
                    None
                };
                Op::Stroke { handle, stroke }
            }
            code::GRADIENT => {
                let [sx, sy, ex, ey] = self.f32s()?;
                let n = self.count(20)?;
                let stops = (0..n)
                    .map(|_| Ok((self.f32s()?, self.f32()?)))
                    .collect::<Result<_, DecodeError>>()?;
                Op::Gradient {
                    handle,
                    gradient: OpGradient {
                        start: [sx, sy],
                        end: [ex, ey],
                        stops,
                        frame: self.f32s()?,
                    },
                }
            }
            code::SHADOW => {
                let shadow = if self.flag(op)? {
                    let color = self.f32s()?;
                    let [opacity, radius, dx, dy] = self.f32s()?;
                    let path = if self.flag(op)? {
                        Some(self.path(op)?)
                    } else {
                        None
                    };
                    Some(OpShadow {
                        color,
                        opacity,
                        radius,
                        offset: [dx, dy],
                        path,
                    })
                } else {
                    None
                };
                Op::Shadow { handle, shadow }
            }
            code::TEXT => {
                let n = self.count(1)?;
                let text = std::str::from_utf8(self.take(n)?)
                    .map_err(|_| DecodeError::NotUtf8)?
                    .to_string();
                let font = match self.u8()? {
                    0 => FontKind::System,
                    1 => FontKind::Rounded,
                    value => return Err(DecodeError::BadValue { op, value }),
                };
                let [size, weight] = self.f32s()?;
                let color = self.f32s()?;
                let frame = self.f32s()?;
                let align = match self.u8()? {
                    0 => Align::Left,
                    1 => Align::Center,
                    2 => Align::Right,
                    value => return Err(DecodeError::BadValue { op, value }),
                };
                let upright = self.flag(op)?;
                Op::Text {
                    handle,
                    text: OpText {
                        text,
                        font,
                        size,
                        weight,
                        color,
                        frame,
                        align,
                        upright,
                    },
                }
            }
            _ => return Err(DecodeError::UnknownOp(op)),
        })
    }
}

// The reference executor.

/// The reference executor: a record per handle, as a backend keeps a layer per handle. What it
/// does with each op is what an executor must do:
/// - `Create` makes a layer of its kind, as a fresh layer is (identity transform, opacity 1, no
///   shadow, mask or sublayers); `Remove` drops it;
/// - `Children` replaces a group's sublayers (the canvas's too), `Mask` sets or clears its mask;
/// - `Transform`, `Opacity` and `Shadow` set a group's properties; `Path`, `Fill` and `Stroke` a
///   shape's; `Gradient` a gradient's; `Text` a text layer's;
/// - anything else is refused: an unknown or reused handle, an op the layer's kind doesn't take.
pub struct OpTree {
    records: HashMap<u32, Record>,
}

/// What one layer holds. `None` content was never set.
struct Record {
    kind: LayerKind,
    children: Vec<u32>,
    mask: u32,
    transform: Transform,
    opacity: f32,
    shadow: Option<OpShadow>,
    path: Option<Vec<PathSegment>>,
    fill: Option<Option<[f32; 4]>>,
    stroke: Option<Option<OpStroke>>,
    gradient: Option<OpGradient>,
    text: Option<OpText>,
}

impl Record {
    fn new(kind: LayerKind) -> Record {
        Record {
            kind,
            children: vec![],
            mask: 0,
            transform: Transform::identity(),
            opacity: 1.0,
            shadow: None,
            path: None,
            fill: None,
            stroke: None,
            gradient: None,
            text: None,
        }
    }
}

impl Default for OpTree {
    fn default() -> Self {
        OpTree::new()
    }
}

impl OpTree {
    /// An empty canvas (handle 0).
    pub fn new() -> OpTree {
        OpTree {
            records: HashMap::from([(CANVAS, Record::new(LayerKind::Group))]),
        }
    }

    /// Applies one frame's ops, stopping at the first it refuses.
    pub fn apply(&mut self, ops: &[Op]) -> Result<(), DecodeError> {
        for op in ops {
            self.apply_one(op)?;
        }
        Ok(())
    }

    fn apply_one(&mut self, op: &Op) -> Result<(), DecodeError> {
        use LayerKind::{Gradient, Group, Shape, Text};
        let handle = op.handle();
        match op {
            Op::EndFrame => {}
            Op::Create { kind, .. } => {
                if self.records.contains_key(&handle) {
                    return Err(DecodeError::HandleInUse(handle));
                }
                self.records.insert(handle, Record::new(*kind));
            }
            Op::Remove { .. } => {
                self.layer(op, None)?;
                self.records.remove(&handle);
            }
            Op::Children { children, .. } => {
                for &c in children {
                    self.attachable(op, c)?;
                }
                self.layer(op, Some(Group))?.children.clone_from(children);
            }
            Op::Mask { container, .. } => {
                if *container != 0 && self.attachable(op, *container)? != Group {
                    return Err(DecodeError::WrongKind {
                        op: op.code(),
                        handle: *container,
                    });
                }
                self.layer(op, Some(Group))?.mask = *container;
            }
            Op::Transform { transform, .. } => self.layer(op, Some(Group))?.transform = *transform,
            Op::Opacity { opacity, .. } => self.layer(op, Some(Group))?.opacity = *opacity,
            Op::Shadow { shadow, .. } => self.layer(op, Some(Group))?.shadow.clone_from(shadow),
            Op::Path { path, .. } => self.layer(op, Some(Shape))?.path = Some(path.clone()),
            Op::Fill { color, .. } => self.layer(op, Some(Shape))?.fill = Some(*color),
            Op::Stroke { stroke, .. } => self.layer(op, Some(Shape))?.stroke = Some(stroke.clone()),
            Op::Gradient { gradient, .. } => {
                self.layer(op, Some(Gradient))?.gradient = Some(gradient.clone())
            }
            Op::Text { text, .. } => self.layer(op, Some(Text))?.text = Some(text.clone()),
        }
        Ok(())
    }

    /// The record `op` is for: one that exists, of `kind` when given. The canvas takes only
    /// `Children`.
    fn layer(&mut self, op: &Op, kind: Option<LayerKind>) -> Result<&mut Record, DecodeError> {
        let handle = op.handle();
        let wrong = DecodeError::WrongKind {
            op: op.code(),
            handle,
        };
        if handle == CANVAS && !matches!(op, Op::Children { .. }) {
            return Err(wrong);
        }
        let r = self
            .records
            .get_mut(&handle)
            .ok_or(DecodeError::UnknownHandle(handle))?;
        if kind.is_some_and(|k| k != r.kind) {
            return Err(wrong);
        }
        Ok(r)
    }

    /// The kind of `h`, a layer `op` attaches as a sublayer or mask: one that exists and isn't
    /// the canvas.
    fn attachable(&self, op: &Op, h: u32) -> Result<LayerKind, DecodeError> {
        if h == CANVAS {
            return Err(DecodeError::WrongKind {
                op: op.code(),
                handle: h,
            });
        }
        self.records
            .get(&h)
            .map(|r| r.kind)
            .ok_or(DecodeError::UnknownHandle(h))
    }

    /// Whether the tree under the canvas is exactly `list`: every layer's kind, properties,
    /// sublayers and mask, and no layer held outside it. The error names the first difference
    /// by its path of node ids (never a text layer's string).
    pub fn matches(&self, list: &DisplayList) -> Result<(), String> {
        let canvas = &self.records[&CANVAS];
        let [root] = canvas.children[..] else {
            return Err(format!(
                "the canvas holds {} layers, not 1",
                canvas.children.len()
            ));
        };
        let mut seen = HashSet::new();
        self.check(root, &list.root, "", &mut seen)?;
        if let Some(stray) = self
            .records
            .keys()
            .filter(|&&h| h != CANVAS && !seen.contains(&h))
            .min()
        {
            return Err(format!("handle {stray} is held but not in the tree"));
        }
        Ok(())
    }

    fn check(
        &self,
        h: u32,
        node: &Node,
        parent: &str,
        seen: &mut HashSet<u32>,
    ) -> Result<(), String> {
        let id = node.id();
        let here = format!("{parent}/{}#{}", id.0, id.1);
        let r = self.record(h, &here, seen)?;
        let kind = LayerKind::of(node);
        if r.kind != kind {
            return Err(format!("{here}: a {:?} layer, not {kind:?}", r.kind));
        }
        let differs = |what: &str| Err(format!("{here}: the {what} differs"));
        match node {
            Node::Group {
                transform,
                opacity,
                mask,
                shadow,
                children,
                ..
            } => {
                if r.transform != *transform {
                    return differs("transform");
                }
                if r.opacity != *opacity {
                    return differs("opacity");
                }
                if r.shadow != shadow.as_ref().map(OpShadow::of) {
                    return differs("shadow");
                }
                match mask {
                    None if r.mask != 0 => return differs("mask"),
                    None => {}
                    Some(Mask::Shapes(nodes)) => {
                        let there = format!("{here}/mask");
                        let c = self.record(r.mask, &there, seen)?;
                        let plain = Record::new(LayerKind::Group);
                        if c.kind != LayerKind::Group
                            || c.transform != plain.transform
                            || c.opacity != plain.opacity
                            || c.shadow.is_some()
                            || c.mask != 0
                        {
                            return Err(format!("{there}: not a plain container"));
                        }
                        self.check_list(&c.children, nodes, &there, seen)?;
                    }
                }
                self.check_list(&r.children, children, &here, seen)
            }
            Node::Shape {
                fill: Some(paint @ Paint::Linear { .. }),
                ..
            } => {
                if r.gradient != OpGradient::of(paint) {
                    return differs("gradient");
                }
                Ok(())
            }
            Node::Shape {
                path, fill, stroke, ..
            } => {
                if !r
                    .path
                    .as_ref()
                    .is_some_and(|p| p.iter().copied().eq(path.segments()))
                {
                    return differs("path");
                }
                let fill = match fill {
                    Some(Paint::Solid(c)) => Some(rgba(*c)),
                    _ => None,
                };
                if r.fill != Some(fill) {
                    return differs("fill");
                }
                if r.stroke != Some(stroke.as_ref().map(OpStroke::of)) {
                    return differs("stroke");
                }
                Ok(())
            }
            Node::Text(run) => {
                if r.text != Some(OpText::of(run)) {
                    return differs("text");
                }
                Ok(())
            }
        }
    }

    fn check_list(
        &self,
        handles: &[u32],
        nodes: &[Node],
        here: &str,
        seen: &mut HashSet<u32>,
    ) -> Result<(), String> {
        if handles.len() != nodes.len() {
            return Err(format!(
                "{here}: {} sublayers, not {}",
                handles.len(),
                nodes.len()
            ));
        }
        for (&h, n) in handles.iter().zip(nodes) {
            self.check(h, n, here, seen)?;
        }
        Ok(())
    }

    /// `h`'s record, seen for the first time.
    fn record(&self, h: u32, here: &str, seen: &mut HashSet<u32>) -> Result<&Record, String> {
        let r = self
            .records
            .get(&h)
            .ok_or_else(|| format!("{here}: handle {h} doesn't exist"))?;
        if !seen.insert(h) {
            return Err(format!("{here}: handle {h} is in the tree twice"));
        }
        Ok(r)
    }
}
