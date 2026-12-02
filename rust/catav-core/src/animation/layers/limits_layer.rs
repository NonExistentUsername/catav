//! `Animation/Layers/LimitsLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::geom::clamp;
use crate::math::max;

/// Keeps the face, paw size, body squash and eye cover within their ranges after the layers
/// above have added to them.
#[derive(Clone, Copy, Debug, Default)]
pub struct LimitsLayer;

impl AnimationLayer for LimitsLayer {
    fn apply(&mut self, frame: &mut AnimationFrame, _ctx: &mut AnimationContext) {
        let p = &mut frame.pose;
        p.eye_smile = clamp(p.eye_smile, 0.0, 1.0);
        p.duck = clamp(p.duck, 0.0, 1.0);
        p.paw_scale = max(p.paw_scale, 0.5);
        p.pupil = clamp(p.pupil, 0.0, 1.0);
        p.mouth_open = clamp(p.mouth_open, 0.0, 1.0);
        p.tongue = clamp(p.tongue, 0.0, 1.0);
        p.body_squash = clamp(p.body_squash, 0.0, 1.0);
        p.cover_eyes = clamp(p.cover_eyes, 0.0, 1.0);
    }
}
