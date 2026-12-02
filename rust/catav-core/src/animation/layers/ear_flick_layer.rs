//! `Animation/Layers/EarFlickLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::modes::r#trait::Trait;
use crate::random::Random;
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EarFlicks {
    pub on: bool,
}

impl EarFlicks {
    pub const fn new(on: bool) -> EarFlicks {
        EarFlicks { on }
    }
}

impl Trait for EarFlicks {
    fn standard() -> EarFlicks {
        EarFlicks::new(false)
    }
}

/// An occasional flick of the right ear, when the mode has them.
#[derive(Clone, Debug)]
pub struct EarFlickLayer {
    ear_flicks: EarFlicks,
    rng: Random,
    next_sleep_flick: f64,
    sleep_flick_start: f64,
}

impl Default for EarFlickLayer {
    fn default() -> EarFlickLayer {
        EarFlickLayer {
            ear_flicks: EarFlicks::standard(),
            rng: Random::new(0xEA4F1),
            next_sleep_flick: 10.0,
            sleep_flick_start: f64::NEG_INFINITY,
        }
    }
}

impl AnimationLayer for EarFlickLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.ear_flicks = mode.get::<EarFlicks>();
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let t = ctx.now;
        if self.ear_flicks.on {
            if t >= self.next_sleep_flick {
                self.sleep_flick_start = t;
                self.next_sleep_flick = t + self.rng.in_closed(8.0..=15.0);
            }
            let flick_u = (t - self.sleep_flick_start) / 0.25;
            if (0.0..1.0).contains(&flick_u) {
                frame.pose.ear_r += 0.3 * (PI * flick_u).sin();
            }
        }
    }
}
