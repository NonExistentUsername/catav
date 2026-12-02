//! `Animation/Layers/PostureLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::behavior::cat_brain::BrainOutput;
use crate::behavior::key_mirror::PawCommand;
use crate::geom::clamp;
use crate::rig::spring::Spring;

/// While typing, the body does the reaching: it leans toward the keys and lifts for lower rows,
/// and the head follows the body.
#[derive(Clone, Debug)]
pub struct PostureLayer {
    lean: Spring,
    ema_x: f64,
    lean_target: f64,
    reach: Spring,
    reach_target: f64,
    last_typing_at: f64,
}

impl Default for PostureLayer {
    fn default() -> PostureLayer {
        PostureLayer {
            lean: Spring::new(0.0, None, 0.14),
            ema_x: 100.0,
            lean_target: 0.0,
            reach: Spring::new(0.0, None, 0.1),
            reach_target: 0.0,
            last_typing_at: f64::NEG_INFINITY,
        }
    }
}

impl AnimationLayer for PostureLayer {
    fn receive(&mut self, output: &BrainOutput, ctx: &mut AnimationContext) {
        for c in &output.paw_commands {
            let PawCommand::Press { paw, target, .. } = *c else {
                continue;
            };
            let goal = ctx.layout.canvas_point(target, &ctx.geometry);
            self.last_typing_at = ctx.now;
            // The body does the reaching: lean toward where typing is happening, and further
            // when a key is beyond comfortable reach; lean forward for lower rows.
            self.ema_x += 0.3 * (goal.x - self.ema_x);
            let unleaned = ctx.layout.shoulder(paw);
            let l0 = unleaned.distance(goal);
            let extra =
                (if goal.x < unleaned.x { -1.0 } else { 1.0 }) * clamp(l0 - 38.0, 0.0, 16.0);
            self.lean_target = clamp(
                clamp(0.22 * (self.ema_x - 100.0), -8.0, 8.0) + extra,
                -22.0,
                22.0,
            );
            self.reach_target = clamp((goal.y - 112.0) * 0.3, 0.0, 9.0);
        }
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let t = ctx.now;
        self.lean.target = if t - self.last_typing_at < 0.6 {
            self.lean_target
        } else {
            0.0
        };
        self.lean.step(ctx.dt);
        frame.pose.body_lean += self.lean.value;
        self.reach.target = if t - self.last_typing_at < 0.6 {
            self.reach_target
        } else {
            0.0
        };
        self.reach.step(ctx.dt);
        frame.pose.body_lift += self.reach.value;

        // The head follows the leaning body (which rotates rather than slides).
        frame.pose.head_offset.dx += frame.pose.body_lean * 0.55;
        frame.pose.head_tilt += ctx.layout.lean_angle(frame.pose.body_lean) * 0.6;
        frame.pose.head_offset.dy +=
            frame.pose.body_lift + frame.pose.body_squash * 6.0 - frame.pose.breath * 0.6;
    }
}
