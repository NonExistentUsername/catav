//! The drawing halves of the props in `CatKit/Modules` (each Swift file's `PropDrawing` class),
//! one Rust file per Swift file, by module folder. Each is a
//! [`PropArt`](crate::render::prop_layers::PropArt) registered by `PropID` in
//! [`PropArtRegistry::standard`](crate::render::prop_layers::PropArtRegistry::standard); the
//! props' logic (state, variant, schedules) is in `catav_core::modules`.
//!
//! Swift builds a drawing's layers once and `apply` changes a few of them each frame. Here an art
//! keeps what Swift's layers held between frames (built paths, colors, and the history state of
//! map §4) and returns the frame's nodes from `draw`, which runs exactly when `apply` ran. Every
//! draw returns every part (Swift's fixed `parts`), so the renderer always knows what a drawing
//! wears where.

pub mod battery;
pub mod caps_lock_light;
pub mod christmas;
pub mod headphones;
pub mod keyboard_backlight;
pub mod new_year;
pub mod night_eyes;
pub mod popcorn;
pub mod reactions;
pub mod routines;

use crate::color::RGBA;
use crate::display_list::{Mask, Node, NodeId, Paint, Stroke};
use crate::path::MutablePath;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::geom::{Point, Rect, Size};
use catav_core::math::{max, min};

/// A fill (`fillColor`).
pub(crate) fn solid(c: RGBA) -> Option<Paint> {
    Some(Paint::Solid(c))
}

/// A solid stroke (`strokeColor`, `lineWidth`); caps and joins are round, as `LayerKit.shape`
/// sets them.
pub(crate) fn line(color: RGBA, width: f64) -> Option<Stroke> {
    Some(Stroke {
        width: width as f32,
        color,
        dash: None,
    })
}

/// A dashed stroke (`lineDashPattern`, phase 0).
pub(crate) fn dashed(color: RGBA, width: f64, dash: &[f64]) -> Option<Stroke> {
    Some(Stroke {
        width: width as f32,
        color,
        dash: Some(dash.iter().map(|d| *d as f32).collect()),
    })
}

/// A `CAShapeLayer`: `None` when its path draws nothing (empty, or no path yet).
pub(crate) fn shape(
    id: NodeId,
    path: &MutablePath,
    fill: Option<Paint>,
    stroke: Option<Stroke>,
) -> Option<Node> {
    Some(Node::shape(id, path.path()?, fill, stroke))
}

/// A raw `CAShapeLayer` used as a mask (or `LayerKit.shape(c, fill: RGBA(0))`): the path filled
/// opaque black.
pub(crate) fn mask_of(id: NodeId, path: &MutablePath) -> Option<Mask> {
    let fill = shape(id, path, solid(RGBA::hex(0x000000, 1.0)), None)?;
    Some(Mask::Shapes(vec![fill].into()))
}

/// A canvas-sized `CAGradientLayer` (axial, `startPoint`/`endPoint` in its unit space).
pub(crate) fn gradient(
    id: NodeId,
    c: Size,
    start: Point,
    end: Point,
    colors: &[RGBA],
    locations: Option<&[f32]>,
) -> Option<Node> {
    let frame = Rect::new(0.0, 0.0, c.width, c.height);
    let paint = Paint::linear(start, end, colors, locations, frame);
    Some(Node::shape(
        id,
        crate::path::rect(frame)?,
        Some(paint),
        None,
    ))
}

/// A canvas-sized `CAGradientLayer` masked by `mask`'s path. `None` when the mask covers
/// nothing.
pub(crate) fn masked_gradient(
    id: NodeId,
    c: Size,
    start: Point,
    end: Point,
    colors: &[RGBA],
    locations: Option<&[f32]>,
    mask: &MutablePath,
) -> Option<Node> {
    let m = mask_of(id, mask)?;
    Some(gradient(id, c, start, end, colors, locations)?.with_mask(m))
}

/// A part that is always worn (Swift's fixed `parts`): `node`, or an empty group named `id`
/// when there is nothing to draw (a hidden layer, or a shape without a path).
pub(crate) fn part(id: NodeId, node: Option<Node>) -> Node {
    node.unwrap_or_else(|| Node::group(id, vec![]))
}

/// `min(1, max(0, pose.shown)) * (1 - pose.leaving)`: how present a prop that fades in and out
/// is (the snow, the garland, the fireworks).
pub(crate) fn presence(pose: &PropPose) -> f64 {
    min(1.0, max(0.0, pose.shown)) * (1.0 - pose.leaving)
}
