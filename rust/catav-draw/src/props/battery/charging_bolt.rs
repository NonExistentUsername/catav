//! `CatKit/Modules/Battery/ChargingBolt.swift`'s `ChargingBoltDrawing` (the prop is
//! `catav_core::modules::battery::charging_bolt`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId, Shadow, make_translation};
use crate::path::MutablePath;
use crate::props::{line, part, solid};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Vector};
use catav_core::math::{max, min};
use tiny_skia::Path;

const ID: NodeId = NodeId::new("chargingBolt");

/// A 5×8-unit bolt (`#FFD23F`, a darker edge, a soft glow) right of the cat's head, rising a
/// little as it fades.
pub struct ChargingBoltDrawing {
    bolt: Option<Path>,
}

impl Default for ChargingBoltDrawing {
    fn default() -> ChargingBoltDrawing {
        ChargingBoltDrawing::new()
    }
}

impl ChargingBoltDrawing {
    pub fn new() -> ChargingBoltDrawing {
        let o = Point::new(142.0, 62.0);
        let mut p = MutablePath::new();
        p.move_to(Point::new(o.x + 1.6, o.y));
        p.add_line(Point::new(o.x - 1.8, o.y + 4.6));
        p.add_line(Point::new(o.x + 0.3, o.y + 4.6));
        p.add_line(Point::new(o.x - 1.0, o.y + 8.0));
        p.add_line(Point::new(o.x + 2.6, o.y + 3.2));
        p.add_line(Point::new(o.x + 0.5, o.y + 3.2));
        p.close_subpath();
        ChargingBoltDrawing { bolt: p.path() }
    }
}

impl PropArt for ChargingBoltDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let u = min(1.0, max(0.0, pose.fill));
        let (fade_in, fade_out) = (min(1.0, u / 0.15), min(1.0, (1.0 - u) / 0.35));
        let opacity = min(fade_in, fade_out) * min(1.0, max(0.0, pose.shown));
        let bolt = self.bolt.as_ref().map(|path| {
            // The glow has no shadow path: it is cast from the bolt's fill and edge, on screen
            // and in `render(in:)` alike.
            Node::shape(
                ID,
                path.clone(),
                solid(RGBA::hex(0xFFD23F, 1.0)),
                line(RGBA::hex(0xB8860B, 1.0), 0.35),
            )
            .with_shadow(Shadow {
                color: RGBA::hex(0xFFD23F, 1.0),
                opacity: 0.8,
                radius: 2.0,
                offset: Vector::ZERO,
                path: None,
            })
            .with_opacity(opacity as f32)
            .with_transform(make_translation(0.0, -2.0 * u))
        });
        PropOutput {
            nodes: vec![(PropAnchor::Scene, part(ID, bolt))],
            ..PropOutput::default()
        }
    }
}
