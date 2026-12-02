//! `Animation/Layers/GazeLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::behavior::cat_brain::{BrainOutput, Gaze};
use crate::geom::{Point, clamp};
use crate::rig::spring::SpringPoint;

/// Where the cat looks: the eyes dart quickly; the head follows them slowly.
#[derive(Clone, Debug)]
pub struct GazeLayer {
    gaze_spring: SpringPoint,
    gaze_target: Point,
    head_gaze: SpringPoint,
}

impl Default for GazeLayer {
    fn default() -> GazeLayer {
        GazeLayer {
            gaze_spring: SpringPoint::new(Point::ZERO, None, 0.06),
            gaze_target: Point::ZERO,
            head_gaze: SpringPoint::new(Point::ZERO, None, 0.25),
        }
    }
}

impl AnimationLayer for GazeLayer {
    fn receive(&mut self, output: &BrainOutput, ctx: &mut AnimationContext) {
        match output.gaze {
            Gaze::Keyboard(u) => {
                let c = ctx.layout.canvas_point(u, &ctx.geometry);
                self.gaze_target = Point::new(
                    clamp((c.x - 100.0) / 45.0, -1.0, 1.0),
                    clamp((c.y - 62.0) / 60.0, -1.0, 1.0),
                );
            }
            Gaze::Pointer(pt) => {
                self.gaze_target = Point::new(
                    clamp((pt.x - 100.0) / 90.0, -1.0, 1.0),
                    clamp((pt.y - 62.0) / 90.0, -1.0, 1.0),
                );
            }
            Gaze::User => self.gaze_target = Point::ZERO,
            Gaze::None => self.gaze_target = Point::new(0.0, 0.15),
        }
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        self.gaze_spring.set_target(self.gaze_target);
        self.gaze_spring.step(ctx.dt);
        self.head_gaze.set_target(self.gaze_target);
        self.head_gaze.step(ctx.dt);
        frame.pose.gaze.dx = clamp(frame.pose.gaze.dx + self.gaze_spring.value().x, -1.0, 1.0);
        frame.pose.gaze.dy = clamp(frame.pose.gaze.dy + self.gaze_spring.value().y, -1.0, 1.0);
        frame.pose.head_tilt += self.head_gaze.value().x * 0.03;
        frame.pose.head_offset.dx += self.head_gaze.value().x * 0.6;
        frame.pose.head_offset.dy += self.head_gaze.value().y * 0.8;
    }
}
