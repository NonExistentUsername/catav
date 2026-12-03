//! `CatKit/Behavior/CapsLockLight.swift`'s `CapsLockLightDrawing` (the prop is
//! `catav_core::behavior::caps_lock_light`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId, Shadow};
use crate::path::ellipse_in;
use crate::props::{part, presence, solid};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Rect, Vector};
use catav_core::keyboard::key_code::KeyCode;
use tiny_skia::Path;

const ID: NodeId = NodeId::new("capsLockLight");

/// A 1.6-unit dot at the key's top-left, a bright core in a soft glow.
pub struct CapsLockLightDrawing {
    dot: Option<Path>,
}

impl CapsLockLightDrawing {
    /// Green, so it never reads as a pressed key (those light in the eye color).
    pub fn color() -> RGBA {
        RGBA::hex(0x3BE36B, 1.0)
    }

    pub fn new(scene: &PropScene) -> CapsLockLightDrawing {
        let key = scene.key_rect(KeyCode::CAPS_LOCK).unwrap_or(Rect::ZERO);
        let d = 1.6;
        CapsLockLightDrawing {
            dot: ellipse_in(Rect::new(key.min_x() + 2.2, key.min_y() + 2.2, d, d)),
        }
    }
}

impl PropArt for CapsLockLightDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let dot = self.dot.as_ref().map(|path| {
            Node::shape(ID, path.clone(), solid(Self::color()), None)
                .with_shadow(Shadow {
                    color: Self::color(),
                    opacity: 0.55,
                    radius: 2.4,
                    offset: Vector::ZERO,
                    path: Some(path.clone().into()),
                })
                .with_opacity(presence(pose) as f32)
        });
        PropOutput {
            nodes: vec![(PropAnchor::OnKeyboard, part(ID, dot))],
            ..PropOutput::default()
        }
    }
}
