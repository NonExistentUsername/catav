//! `Animation/AnimationLayer.swift` (`LayerSpec::standard` arrives with the layers, Task 6).

use super::clips::ClipID;
use super::pose::Pose;
use crate::behavior::behavior_catalog::BehaviorCatalog;
use crate::behavior::cat_brain::BrainOutput;
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::paw_planner::Paw;
use crate::geom::Point;
use crate::keyboard::key_code::KeyCode;
use crate::keyboard::keyboard_geometry::KeyboardGeometry;
use crate::layout::CatLayout;
use std::ops::{Index, IndexMut};
use std::sync::Arc;

/// One part of the cat's motion (breathing, blinks, the tail, the paws, …). The animator calls
/// every layer of its catalog in order: `enter` when the mode changes (read the mode's traits
/// here, never per frame), `receive` with the brain's output, `paw_landed` for each paw landing,
/// `clip_event` for each clip start, marker and end, then `apply` to add the layer's motion to the frame.
pub trait AnimationLayer: Send {
    fn enter(
        &mut self,
        _mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
    }
    fn receive(&mut self, _output: &BrainOutput, _ctx: &mut AnimationContext) {}
    fn paw_landed(&mut self, _landing: &PawLanding, _ctx: &mut AnimationContext) {}
    fn clip_event(&mut self, _event: &ClipEvent, _ctx: &mut AnimationContext) {}
    fn apply(&mut self, _frame: &mut AnimationFrame, _ctx: &mut AnimationContext) {}
}

/// Something that happened to a playing clip. A clip cut short (cleared by a mode, or restarted)
/// ends with `cut: true`.
#[derive(Clone, PartialEq, Debug)]
pub enum ClipEvent {
    Started(ClipID),
    Marker(ClipID, String),
    Ended { clip: ClipID, cut: bool },
}

/// A paw came down on a key.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PawLanding {
    pub paw: Paw,
    pub code: KeyCode,
}

impl PawLanding {
    pub fn new(paw: Paw, code: KeyCode) -> PawLanding {
        PawLanding { paw, code }
    }
}

/// What every layer may read, kept by the animator across frames. Layers treat it as read-only,
/// except that the paws layer appends to `landings`.
#[derive(Clone, Debug)]
pub struct AnimationContext {
    pub now: f64,
    /// This frame's time step, clamped to 0…0.1 s.
    pub dt: f64,
    pub layout: CatLayout,
    pub geometry: KeyboardGeometry,
    pub reduce_motion: bool,
    pub anticipating_grab: bool,
    pub in_zone: bool,
    /// When the current mode began.
    pub mode_since: f64,
    /// Appended by the paws layer; the animator passes them to every layer's `paw_landed`.
    pub landings: Vec<PawLanding>,
    /// Appended by the clip layer; the animator passes them to every layer's `clip_event`.
    pub clip_events: Vec<ClipEvent>,
}

impl AnimationContext {
    pub fn new(layout: CatLayout, geometry: KeyboardGeometry) -> AnimationContext {
        AnimationContext {
            now: 0.0,
            dt: 0.0,
            layout,
            geometry,
            reduce_motion: false,
            anticipating_grab: false,
            in_zone: false,
            mode_since: 0.0,
            landings: vec![],
            clip_events: vec![],
        }
    }

    pub fn motion(&self) -> f64 {
        if self.reduce_motion { 0.5 } else { 1.0 }
    }
}

/// One value per paw, stored inline so filling it allocates nothing. `PawPair<Option<T>>` stands
/// in for Swift's `[Paw: T]` (no entry is `None`).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct PawPair<T> {
    pub left: T,
    pub right: T,
}

impl<T> PawPair<T> {
    pub fn new(left: T, right: T) -> PawPair<T> {
        PawPair { left, right }
    }
}

impl<T> Index<Paw> for PawPair<T> {
    type Output = T;
    fn index(&self, paw: Paw) -> &T {
        if paw == Paw::Left {
            &self.left
        } else {
            &self.right
        }
    }
}

impl<T> IndexMut<Paw> for PawPair<T> {
    fn index_mut(&mut self, paw: Paw) -> &mut T {
        if paw == Paw::Left {
            &mut self.left
        } else {
            &mut self.right
        }
    }
}

impl<T> PawPair<Option<T>> {
    /// No paw has an entry (Swift's `isEmpty` on `[Paw: T]`).
    pub fn is_empty(&self) -> bool {
        self.left.is_none() && self.right.is_none()
    }
}

/// The frame being built: the pose, and what earlier layers leave for later ones.
#[derive(Clone, PartialEq, Debug)]
pub struct AnimationFrame {
    pub pose: Pose,
    /// Where the mode wants free paws to rest.
    pub rest_paws: PawPair<Option<Point>>,
    /// Clips pulling paws toward a point, with a 0…1 weight.
    pub paw_pulls: PawPair<Option<(Point, f64)>>,
    /// How much each paw's landing still bumps the body, 0…1.
    /// A paw no layer has bumped reads 0, so a catalog without the bump layer has no bump.
    pub land_bump: PawPair<f64>,
    pub pressed_keys: Vec<KeyCode>,
    pub landed_keys: Vec<KeyCode>,
}

impl AnimationFrame {
    pub fn new(pose: Pose) -> AnimationFrame {
        AnimationFrame {
            pose,
            rest_paws: PawPair::default(),
            paw_pulls: PawPair::default(),
            land_bump: PawPair::new(0.0, 0.0),
            pressed_keys: vec![],
            landed_keys: vec![],
        }
    }
}

/// Makes a layer for a layout and the catalog it belongs to.
pub type LayerMaker = dyn Fn(&CatLayout, &BehaviorCatalog) -> Box<dyn AnimationLayer> + Send + Sync;

/// A named layer factory. Names are unique within a catalog.
#[derive(Clone)]
pub struct LayerSpec {
    pub name: &'static str,
    pub make: Arc<LayerMaker>,
}

impl LayerSpec {
    pub fn new(
        name: &'static str,
        make: impl Fn(&CatLayout, &BehaviorCatalog) -> Box<dyn AnimationLayer> + Send + Sync + 'static,
    ) -> LayerSpec {
        LayerSpec {
            name,
            make: Arc::new(make),
        }
    }
}
