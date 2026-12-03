//! `CatKit/Modules/Christmas/FallingSnow.swift`'s `FallingSnowDrawing` (the prop is
//! `catav_core::modules::christmas::falling_snow`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId};
use crate::path::MutablePath;
use crate::props::{line, presence, shape, solid};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::Rect;
use catav_core::layout::CatLayout;
use catav_core::random::Random;
use std::f64::consts::PI;

const ID: fn(&'static str) -> NodeId = NodeId::new;

#[derive(Clone, Copy, Debug)]
struct Flake {
    x: f64,
    y: f64,
    r: f64,
    speed: f64,
    phase: f64,
}

/// The signed-off snowfall: soft flakes in two depths (small ones behind the cat, a few larger
/// ones in front), each with a faint cool rim so they read on light desktops. They drift down and
/// sway, from the prop's clock; each depth is one batched shape (`farFlakes`, `nearFlakes`).
pub struct FallingSnowDrawing {
    far: Vec<Flake>,
    near: Vec<Flake>,
}

impl FallingSnowDrawing {
    /// Far flakes fall behind the keyboard, which hides them; near ones melt into the drift on
    /// its top edge (y 108.6) instead of blinking out on the bezel in front of everything.
    pub const FAR_BOTTOM: f64 = 112.0;
    pub const NEAR_BOTTOM: f64 = 104.5;

    pub fn new(_layout: &CatLayout) -> FallingSnowDrawing {
        // The signed-off starting positions and sizes (seed 2026); speeds and sway from a second
        // stream.
        let (mut rng, mut motion) = (Random::new(2026), Random::new(2027));
        let (mut far, mut near) = (vec![], vec![]);
        for i in 0..34 {
            let x = rng.in_closed(4.0..=196.0);
            let y = rng.in_closed(2.0..=104.0);
            let is_near = i % 3 == 0;
            let r = if is_near {
                rng.in_closed(1.4..=1.9)
            } else {
                rng.in_closed(0.7..=1.1)
            };
            let speed = motion.in_closed(6.0..=10.0) * if is_near { 1.15 } else { 1.0 };
            let phase = motion.in_closed(0.0..=(2.0 * PI));
            let f = Flake {
                x,
                y,
                r,
                speed,
                phase,
            };
            if is_near {
                near.push(f);
            } else {
                far.push(f);
            }
        }
        FallingSnowDrawing { far, near }
    }

    /// Each flake falls at its speed, sways ±2 units, and wraps from `bottom` back to the top.
    fn path(flakes: &[Flake], clock: f64, bottom: f64) -> MutablePath {
        let mut p = MutablePath::with_capacity(6 * flakes.len());
        let (t, span) = (clock, bottom + 4.0);
        for f in flakes {
            let mut y = (f.y + 4.0 + f.speed * t) % span - 4.0;
            if y < -4.0 {
                y += span;
            }
            let x = f.x + 2.0 * (t * 0.7 + f.phase).sin();
            p.add_ellipse(Rect::new(x - f.r, y - f.r, 2.0 * f.r, 2.0 * f.r));
        }
        p
    }
}

impl PropArt for FallingSnowDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        clock: f64,
    ) -> PropOutput {
        let far = shape(
            ID("farFlakes"),
            &Self::path(&self.far, clock, Self::FAR_BOTTOM),
            solid(RGBA::hex(0xFFFFFF, 0.75)),
            line(RGBA::hex(0x9DB2C6, 0.45), 0.3),
        );
        let near = shape(
            ID("nearFlakes"),
            &Self::path(&self.near, clock, Self::NEAR_BOTTOM),
            solid(RGBA::hex(0xFFFFFF, 0.95)),
            line(RGBA::hex(0x8FA6BC, 0.55), 0.35),
        );
        let o = presence(pose) as f32;
        let back =
            Node::group(ID("fallingSnowBack"), far.into_iter().collect::<Vec<_>>()).with_opacity(o);
        let front = Node::group(ID("fallingSnowFront"), near.into_iter().collect::<Vec<_>>())
            .with_opacity(o);
        PropOutput {
            nodes: vec![
                (PropAnchor::Backdrop, back),
                (PropAnchor::Foreground, front),
            ],
            ..PropOutput::default()
        }
    }
}
