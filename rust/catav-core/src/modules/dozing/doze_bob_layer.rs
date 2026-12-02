//! `Modules/Dozing/DozeBobLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::math::min;
use std::f64::consts::PI;

/// A dozing cat's head bobs slowly as it types: a 3 s sway, and every fourth one a deeper dip that
/// it catches with a small jerk back up. Fades in over 1 s on nodding off.
#[derive(Clone, Debug, Default)]
pub(crate) struct DozeBobLayer {
    dozing_since: Option<f64>,
}

impl AnimationLayer for DozeBobLayer {
    fn enter(&mut self, mode: &ResolvedMode, _previous: &ResolvedMode, ctx: &mut AnimationContext) {
        self.dozing_since = if mode.path.contains(&Mode::DOZING_AT_KEYS) {
            Some(ctx.now)
        } else {
            None
        };
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let Some(since) = self.dozing_since else {
            return;
        };
        let t = ctx.now - since;
        let fade = min(1.0, t);
        let cycle = t / 3.0;
        let phase = cycle - cycle.floor();
        let mut dy = 1.2 * (2.0 * PI * phase).sin();
        if (cycle as i64) % 4 == 3 {
            // the deep dip: sinks, then catches itself
            dy += if phase < 0.8 {
                2.5 * (PI * phase / 0.8).sin()
            } else {
                -1.2 * (PI * (phase - 0.8) / 0.2).sin()
            };
        }
        frame.pose.head_offset.dy += dy * fade * ctx.motion();
        frame.pose.head_tilt += 0.02 * (2.0 * PI * phase + 1.0).sin() * fade * ctx.motion();
    }
}
