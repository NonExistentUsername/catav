//! `CatKit/Modules/Reactions/CopyChip.swift`'s `CopyChipDrawing` and `PasteRippleDrawing` (the
//! props are `catav_core::modules::reactions::copy_chip`).

use crate::display_list::{Node, NodeId, Shadow};
use crate::path::{ellipse_in, rounded_rect};
use crate::props::{line, part, presence, solid};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Rect, Vector};
use catav_core::math::{max, min};
use tiny_skia::Path;

const CHIP: NodeId = NodeId::new("copyChip");
const RING: NodeId = NodeId::new("pasteRipple");

/// A 3×2 rounded chip in the eye color, with a soft glow, held just above the left paw.
pub struct CopyChipDrawing {
    chip: Option<Path>,
}

impl CopyChipDrawing {
    pub fn new(scene: &PropScene) -> CopyChipDrawing {
        let paw = scene.layout.rest_paw_l;
        let r = Rect::new(paw.x - 1.5, paw.y - 6.2, 3.0, 2.0);
        CopyChipDrawing {
            chip: rounded_rect(r, 0.6, 0.6),
        }
    }
}

impl PropArt for CopyChipDrawing {
    /// In the theme's eye color (`retheme`), undimmed.
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let iris = theme.palette().iris;
        let chip = self.chip.as_ref().map(|path| {
            Node::shape(CHIP, path.clone(), solid(iris), None)
                .with_shadow(Shadow {
                    color: iris,
                    opacity: 0.7,
                    radius: 1.8,
                    offset: Vector::ZERO,
                    path: Some(path.clone().into()),
                })
                .with_opacity(presence(pose) as f32)
        });
        PropOutput {
            nodes: vec![(PropAnchor::LeftPaw, part(CHIP, chip))],
            ..PropOutput::default()
        }
    }
}

/// An expanding, fading ring at the keyboard's middle.
pub struct PasteRippleDrawing {
    center: Point,
}

impl PasteRippleDrawing {
    pub fn new(scene: &PropScene) -> PasteRippleDrawing {
        PasteRippleDrawing {
            center: Point::new(
                scene.layout.rest_paw_l.x + 8.0,
                scene.keyboard.min_y() + 3.0,
            ),
        }
    }
}

impl PropArt for PasteRippleDrawing {
    /// Stroked in the theme's eye color (`retheme`), undimmed.
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let u = min(1.0, max(0.0, pose.fill));
        let r = 1.5 + 5.0 * u;
        let c = self.center;
        let ring = ellipse_in(Rect::new(c.x - r, c.y - r * 0.45, 2.0 * r, 0.9 * r));
        let node = ring.map(|path| {
            Node::shape(RING, path, None, line(theme.palette().iris, 0.5))
                .with_opacity(((1.0 - u) * 0.8) as f32)
        });
        PropOutput {
            nodes: vec![(PropAnchor::OnKeyboard, part(RING, node))],
            ..PropOutput::default()
        }
    }
}
