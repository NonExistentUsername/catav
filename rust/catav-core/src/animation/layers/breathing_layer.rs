//! `Animation/Layers/BreathingLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::modes::r#trait::Trait;
use crate::random::Random;
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Breathing {
    pub scale: f64,
    pub period: f64,
    pub sighs: bool,
}

impl Breathing {
    pub const fn new(scale: f64, period: f64, sighs: bool) -> Breathing {
        Breathing {
            scale,
            period,
            sighs,
        }
    }
}

impl Trait for Breathing {
    /// Swift's defaults: `scale: 1, period: 3.0, sighs: false`.
    fn standard() -> Breathing {
        Breathing::new(1.0, 3.0, false)
    }
}

/// Breathing, with an occasional sigh (one deeper breath) when the mode has them.
#[derive(Clone, Debug)]
pub struct BreathingLayer {
    breathing: Breathing,
    rng: Random,
    next_sigh: f64,
    sigh_start: f64,
}

impl Default for BreathingLayer {
    fn default() -> BreathingLayer {
        BreathingLayer {
            breathing: Breathing::standard(),
            rng: Random::new(0xB4EA7),
            next_sigh: 20.0,
            sigh_start: f64::NEG_INFINITY,
        }
    }
}

impl AnimationLayer for BreathingLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.breathing = mode.get::<Breathing>();
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let t = ctx.now;
        let mut breath_amp = self.breathing.scale * ctx.motion();
        if self.breathing.sighs {
            if t >= self.next_sigh {
                self.sigh_start = t;
                self.next_sigh = t + self.rng.in_closed(18.0..=26.0);
            }
            let sigh_u = (t - self.sigh_start) / 4.3;
            if (0.0..1.0).contains(&sigh_u) {
                breath_amp *= 1.0 + 0.8 * (PI * sigh_u).sin();
            }
        }
        frame.pose.breath = breath_amp * (2.0 * PI * t / self.breathing.period).sin();
    }
}
