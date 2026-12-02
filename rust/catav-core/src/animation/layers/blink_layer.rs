//! `Animation/Layers/BlinkLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::modes::r#trait::Trait;
use crate::geom::clamp;
use crate::random::Random;
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Blinking {
    pub on: bool,
}

impl Blinking {
    pub const fn new(on: bool) -> Blinking {
        Blinking { on }
    }
}

impl Trait for Blinking {
    fn standard() -> Blinking {
        Blinking::new(true)
    }
}

/// Blinks (sometimes a double blink) while the eyes are open, when the mode blinks; also clamps
/// how wide the eyes open.
#[derive(Clone, Debug)]
pub struct BlinkLayer {
    blinking: Blinking,
    rng: Random,
    next_blink: f64,
    blink_start: f64,
}

impl Default for BlinkLayer {
    fn default() -> BlinkLayer {
        BlinkLayer {
            blinking: Blinking::standard(),
            rng: Random::new(0xB11C4),
            next_blink: 1.6,
            blink_start: f64::NEG_INFINITY,
        }
    }
}

impl BlinkLayer {
    fn blink_factor(&mut self, eyes: f64, ctx: &AnimationContext) -> f64 {
        let now = ctx.now;
        let blinks = self.blinking.on && eyes > 0.3;
        if !blinks {
            return 1.0;
        }
        if now >= self.next_blink && now - self.blink_start > 0.2 {
            self.blink_start = now;
            let double = self.rng.in_half_open(0.0..1.0) < 0.2;
            self.next_blink = now
                + (if double {
                    0.28
                } else {
                    self.rng.in_closed(2.4..=6.6)
                });
        }
        let u = (now - self.blink_start) / 0.15;
        if !(0.0..1.0).contains(&u) {
            return 1.0;
        }
        1.0 - (PI * u).sin() * 0.95
    }
}

impl AnimationLayer for BlinkLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.blinking = mode.get::<Blinking>();
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        frame.pose.eye_open =
            clamp(frame.pose.eye_open, 0.0, 1.3) * self.blink_factor(frame.pose.eye_open, ctx);
    }
}
