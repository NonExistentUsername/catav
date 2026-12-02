//! `Cat.swift`.

use crate::animation::cat_animator::CatAnimator;
use crate::animation::pose::Pose;
use crate::behavior::behavior_catalog::BehaviorCatalog;
use crate::behavior::cat_brain::{BrainConfig, BrainOutput, CatBrain};
use crate::behavior::senses::stimulus::Stimulus;
use crate::keyboard::key_code::KeyCode;
use crate::keyboard::keyboard_geometry::KeyboardGeometry;
use crate::layout::CatLayout;
use std::sync::Arc;

/// What one frame of the cat produced.
#[derive(Clone, PartialEq, Debug)]
pub struct CatFrame {
    pub output: BrainOutput,
    pub pose: Pose,
    pub pressed_keys: Vec<KeyCode>,
    pub landed_keys: Vec<KeyCode>,
}

/// The cat: a brain that decides and an animator that moves, wired together once.
/// The view, the tests and the golden runner all hold one of these.
pub struct Cat {
    pub brain: CatBrain,
    animator: CatAnimator,
}

impl Cat {
    /// Swift's initializer with `layout: .standard`.
    pub fn new(
        geometry: KeyboardGeometry,
        config: BrainConfig,
        seed: u64,
        start: f64,
        catalog: Arc<BehaviorCatalog>,
    ) -> Cat {
        let brain = CatBrain::new(geometry.clone(), config, seed, start, catalog.clone());
        let animator = CatAnimator::new(CatLayout::standard(), geometry, catalog);
        Cat { brain, animator }
    }

    pub fn geometry(&self) -> &KeyboardGeometry {
        self.brain.geometry()
    }

    pub fn set_geometry(&mut self, geometry: KeyboardGeometry) {
        self.brain.set_geometry(geometry.clone());
        self.animator.set_geometry(geometry);
    }

    pub fn reduce_motion(&self) -> bool {
        self.animator.reduce_motion
    }

    pub fn set_reduce_motion(&mut self, on: bool) {
        self.animator.reduce_motion = on;
    }

    pub fn anticipating_grab(&self) -> bool {
        self.animator.anticipating_grab
    }

    pub fn set_anticipating_grab(&mut self, on: bool) {
        self.animator.anticipating_grab = on;
    }

    pub fn receive(&mut self, stimulus: &dyn Stimulus, t: f64) {
        self.brain.receive(stimulus, t);
    }

    /// Records why the cat does what it does, in each frame's `output.decisions`.
    pub fn tracing(&self) -> bool {
        self.brain.tracing
    }

    pub fn set_tracing(&mut self, on: bool) {
        self.brain.tracing = on;
    }

    /// Ticks the brain at `now`, then moves the animator by `dt`.
    pub fn step(&mut self, dt: f64, now: f64) -> CatFrame {
        let out = self.brain.tick(now);
        let pose = self.animator.step(&out, dt, now);
        CatFrame {
            output: out,
            pose,
            pressed_keys: self.animator.pressed_keys().to_vec(),
            landed_keys: self.animator.landed_keys().to_vec(),
        }
    }
}
