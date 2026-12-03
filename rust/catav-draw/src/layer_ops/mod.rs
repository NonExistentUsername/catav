//! Display lists diffed into the op stream a retained-layer executor applies: the Mac's
//! `LayerExecutor` (`MacShell/Render`) turns it into a `CALayer` tree, one stream per displayed
//! frame. The wire format is the plan's "Op stream" contract
//! (`docs/superpowers/plans/2026-12-03-mac-on-rust.md`):
//!
//! - **Frame:** a [`FORMAT_VERSION`] byte, then ops, each `[code u8][handle u32][payload]`,
//!   little-endian, the last one `EndFrame` (handle 0). An unchanged frame is an empty stream.
//! - **Handles:** 0 is the executor's canvas layer, which holds the list's root. [`LayerDiff`]
//!   issues the others from 1 and never reuses one.
//! - **Ops** (codes 0–13): `EndFrame`, `Create` (a [`LayerKind`]), `Remove`, `Children`, `Mask`,
//!   `Transform`, `Opacity`, `Path`, `Fill`, `Stroke`, `Gradient`, `Shadow`, `Text`, `Animate`,
//!   as [`Op`] lists them. An absent fill, stroke or shadow is its `has` byte 0 with nothing
//!   after it.
//! - **`Animate` (13)**, a group's [`Animation`]: `began` f64 (the session's clock), `duration`
//!   f64, ease u8 (0 linear, 1 easeOut), then n u32 × (key f32, transform `a b c d tx ty` 6 × f32)
//!   and m u32 × (key f32, opacity f32). The start is finite, the duration finite and positive,
//!   and each list's key times ascend within 0 … 1. It goes only in the stream that creates the
//!   layer, never again for that handle; an executor adds it to the layer as a
//!   `CAAnimationGroup` starting `now − began` seconds before the frame is applied (`now` the
//!   frame's session time).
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
//! - a change of layer kind (`Solid` ↔ `Linear` is `CAShapeLayer` ↔ `CAGradientLayer`), or of a
//!   group's animation, is a `Remove` and a `Create` under a new handle;
//! - `Children` is sent only when a parent's child handles changed: a key came, went or moved,
//!   or a child was re-created.
//!
//! [`OpTree`] is the reference executor: what a backend must do with each op, checked against
//! the list it should hold. Pop-up text is typed characters, so [`Op`]'s `Debug` prints
//! `<redacted>` for a `Text` op's string.
//!
//! The parts: `diff` (the differ), `wire` (the byte layout both ways: the encoder the differ
//! writes with, and [`decode`]) and `op_tree` ([`OpTree`]).

mod diff;
mod op_tree;
mod wire;

pub use diff::LayerDiff;
pub use op_tree::OpTree;
pub use wire::{DecodeError, decode};

use crate::color::RGBA;
use crate::display_list::{Align, Animation, FontKind, Node, Paint, Shadow, Stroke, TextRun};
use catav_core::geom::Rect;
use std::fmt;
use tiny_skia::{PathSegment, Transform};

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
    pub const ANIMATE: u8 = 13;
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
    /// A Core Animation animation on the group, sent with its `Create` only.
    Animate {
        handle: u32,
        animation: OpAnimation,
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
            | Op::Text { handle, .. }
            | Op::Animate { handle, .. } => *handle,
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
            Op::Animate { .. } => code::ANIMATE,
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

/// An [`Animation`]: its key times as the stream's f32s.
#[derive(Clone, PartialEq, Debug)]
pub struct OpAnimation {
    pub began: f64,
    pub duration: f64,
    pub ease_out: bool,
    pub transform_keys: Vec<(f32, Transform)>,
    pub opacity_keys: Vec<(f32, f32)>,
}

impl OpAnimation {
    fn of(a: &Animation) -> OpAnimation {
        OpAnimation {
            began: a.began,
            duration: a.duration,
            ease_out: a.ease_out,
            transform_keys: a
                .transform_keys
                .iter()
                .map(|&(at, t)| (at as f32, t))
                .collect(),
            opacity_keys: a
                .opacity_keys
                .iter()
                .map(|&(at, o)| (at as f32, o))
                .collect(),
        }
    }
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
