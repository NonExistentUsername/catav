//! `Animation/Layers/TailLayer.swift`.

use crate::animation::animation_layer::{
    AnimationContext, AnimationFrame, AnimationLayer, PawLanding,
};
use crate::animation::pose::Pose;
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::modes::r#trait::Trait;
use crate::layout::CatLayout;
use crate::rig::spring::{Spring, TailChain};
use std::f64::consts::PI;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TailSway {
    pub amount: f64,
}

impl TailSway {
    pub const fn new(amount: f64) -> TailSway {
        TailSway { amount }
    }
}

impl Trait for TailSway {
    fn standard() -> TailSway {
        TailSway::new(0.11)
    }
}

/// Tail physics: a slow sway, a lash while in the zone, and a flick on every paw landing.
#[derive(Clone, Debug)]
pub struct TailLayer {
    tail: TailChain,
    tail_flick: Spring,
    tail_sway: TailSway,
}

impl TailLayer {
    pub fn new(layout: &CatLayout) -> TailLayer {
        let base = Pose::new(layout);
        let mut tail = TailChain::new(layout.tail_segments, layout.tail_segment_length);
        for _ in 0..120 {
            tail.step(base.tail_base, base.tail_curl, 1.0 / 60.0);
        }
        TailLayer {
            tail,
            tail_flick: Spring::new(0.0, None, 0.12),
            tail_sway: TailSway::standard(),
        }
    }
}

impl AnimationLayer for TailLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.tail_sway = mode.get::<TailSway>();
    }

    fn paw_landed(&mut self, _landing: &PawLanding, ctx: &mut AnimationContext) {
        self.tail_flick
            .kick(if ctx.reduce_motion { 0.8 } else { 2.2 });
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let t = ctx.now;
        let motion = ctx.motion();
        self.tail_flick.step(ctx.dt);
        let sway = self.tail_sway.amount * motion * (t / 1.3 * 2.0).sin();
        let lash = if ctx.in_zone {
            0.22 * motion * (2.0 * PI * t / 0.9).sin()
        } else {
            0.0
        };
        self.tail.step(
            frame.pose.tail_base + sway + lash + self.tail_flick.value,
            frame.pose.tail_curl,
            ctx.dt,
        );
        frame.pose.tail_angles = self.tail.angles();
    }
}
