//! `Animation/CatAnimator.swift`.

use super::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use super::pose::Pose;
use crate::behavior::behavior_catalog::BehaviorCatalog;
use crate::behavior::cat_brain::BrainOutput;
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::keyboard::key_code::KeyCode;
use crate::keyboard::keyboard_geometry::KeyboardGeometry;
use crate::layout::CatLayout;
use crate::math::{max, min};
use std::sync::Arc;

/// Turns the brain's output into a `Pose` every frame, by running the catalog's animation
/// layers in order (mode pose, clips, procedural life, tail, paws; see `LayerSpec::standard`).
///
/// Each frame: layers `enter` a new mode, `receive` the brain's output, hear about paw landings,
/// then `apply` their motion to the frame. A landing while commands are handled reaches every
/// layer before this frame's `apply`; a landing during `apply` takes effect next frame.
pub struct CatAnimator {
    layout: CatLayout,
    /// Where each mode's traits, the clips and the animation layers come from.
    catalog: Arc<BehaviorCatalog>,
    pub reduce_motion: bool,
    /// ⌥ is held over the cat: ears perk up in anticipation of being picked up.
    pub anticipating_grab: bool,
    /// Keys currently shown pressed on the cat's keyboard.
    pressed_keys: Vec<KeyCode>,
    /// One-shot: keys a paw landed on during the last `step`.
    landed_keys: Vec<KeyCode>,
    pose: Pose,

    layers: Vec<Box<dyn AnimationLayer>>,
    /// Also holds the geometry: Swift copies its `geometry` into the context at each step; here the
    /// setter writes it there at once (only `step` reads it).
    ctx: AnimationContext,
    mode: Mode,
    resolved: ResolvedMode,
}

impl CatAnimator {
    pub fn new(
        layout: CatLayout,
        geometry: KeyboardGeometry,
        catalog: Arc<BehaviorCatalog>,
    ) -> CatAnimator {
        let pose = Pose::new(&layout);
        let mut ctx = AnimationContext::new(layout, geometry);
        let resolved = catalog.modes().resolved(Mode::IDLE).clone();
        let mut layers: Vec<Box<dyn AnimationLayer>> = catalog
            .layers()
            .iter()
            .map(|spec| (spec.make)(&layout, &catalog))
            .collect();
        for layer in &mut layers {
            layer.enter(&resolved, &resolved, &mut ctx);
        }
        CatAnimator {
            layout,
            catalog,
            reduce_motion: false,
            anticipating_grab: false,
            pressed_keys: vec![],
            landed_keys: vec![],
            pose,
            layers,
            ctx,
            mode: Mode::IDLE,
            resolved,
        }
    }

    pub fn layout(&self) -> &CatLayout {
        &self.layout
    }

    pub fn catalog(&self) -> &Arc<BehaviorCatalog> {
        &self.catalog
    }

    pub fn geometry(&self) -> &KeyboardGeometry {
        &self.ctx.geometry
    }

    pub fn set_geometry(&mut self, geometry: KeyboardGeometry) {
        self.ctx.geometry = geometry;
    }

    /// Keys currently shown pressed on the cat's keyboard.
    pub fn pressed_keys(&self) -> &[KeyCode] {
        &self.pressed_keys
    }

    /// One-shot: keys a paw landed on during the last `step`.
    pub fn landed_keys(&self) -> &[KeyCode] {
        &self.landed_keys
    }

    pub fn pose(&self) -> &Pose {
        &self.pose
    }

    pub fn step(&mut self, out: &BrainOutput, dt: f64, t: f64) -> Pose {
        self.ctx.now = t;
        self.ctx.dt = min(max(dt, 0.0), 0.1);
        self.ctx.reduce_motion = self.reduce_motion;
        self.ctx.anticipating_grab = self.anticipating_grab;

        if out.mode != self.mode {
            let resolved = self.catalog.modes().resolved(out.mode).clone();
            let previous = std::mem::replace(&mut self.resolved, resolved);
            self.mode = out.mode;
            self.ctx.mode_since = t;
            for layer in &mut self.layers {
                layer.enter(&self.resolved, &previous, &mut self.ctx);
            }
        }
        self.ctx.in_zone = out.in_zone;

        for layer in &mut self.layers {
            layer.receive(out, &mut self.ctx);
        }
        self.deliver_landings();
        self.deliver_clip_events();
        let mut frame = AnimationFrame::new(Pose::new(&self.layout));
        for layer in &mut self.layers {
            layer.apply(&mut frame, &mut self.ctx);
        }
        self.deliver_landings();
        self.deliver_clip_events();

        self.pose = frame.pose;
        self.pressed_keys = frame.pressed_keys;
        self.landed_keys = frame.landed_keys;
        self.pose.clone()
    }

    /// Tells every layer about the clip starts, markers and ends since the last delivery.
    fn deliver_clip_events(&mut self) {
        let events = std::mem::take(&mut self.ctx.clip_events);
        for event in &events {
            for layer in &mut self.layers {
                layer.clip_event(event, &mut self.ctx);
            }
        }
    }

    /// Tells every layer about the paw landings since the last delivery.
    fn deliver_landings(&mut self) {
        let landings = std::mem::take(&mut self.ctx.landings);
        for landing in &landings {
            for layer in &mut self.layers {
                layer.paw_landed(landing, &mut self.ctx);
            }
        }
    }
}
