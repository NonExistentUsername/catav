//! `Animation/Layers/PurrLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::modes::r#trait::Trait;
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PurrTremble {
    pub on: bool,
}

impl PurrTremble {
    pub const fn new(on: bool) -> PurrTremble {
        PurrTremble { on }
    }
}

impl Trait for PurrTremble {
    fn standard() -> PurrTremble {
        PurrTremble::new(false)
    }
}

/// Purr is carried by sound and a whisker tremble, never by shaking the whole body
/// (a 24 Hz jitter beats against the display refresh).
#[derive(Clone, Debug)]
pub struct PurrLayer {
    purr_tremble: PurrTremble,
}

impl Default for PurrLayer {
    fn default() -> PurrLayer {
        PurrLayer {
            purr_tremble: PurrTremble::standard(),
        }
    }
}

impl AnimationLayer for PurrLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.purr_tremble = mode.get::<PurrTremble>();
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        if self.purr_tremble.on {
            frame.pose.whiskers +=
                (if ctx.reduce_motion { 0.15 } else { 0.35 }) * (2.0 * PI * 18.0 * ctx.now).sin();
        }
    }
}
