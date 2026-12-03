//! `CatKit/Modules/Headphones/HeadphonesProp.swift`'s `HeadphonesDrawing` (the prop is
//! `catav_core::modules::headphones::headphones_prop`).

use crate::display_list::{Node, NodeId, Nodes, Shared};
use crate::render::headphones_art::HeadphonesArt;
use crate::render::layer_kit::{LayerKit, transform};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::{Accessory, CatTheme};
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::Point;
use catav_core::layout::CatLayout;

/// One head part, drawn in the theme's headphones colors. Pops in about the top of the head;
/// leaves by lifting up and fading.
pub struct HeadphonesDrawing {
    /// The theme the layers were built for (`retheme`), and the layers.
    look: Option<(CatTheme, Nodes)>,
}

impl HeadphonesDrawing {
    /// Pop-in scales about this point (the band's top).
    pub const ANCHOR: Point = Point { x: 100.0, y: 40.0 };
    /// How far the headphones lift as they leave.
    pub const LIFT: f64 = 8.0;

    pub fn new(_layout: &CatLayout) -> HeadphonesDrawing {
        HeadphonesDrawing { look: None }
    }

    /// The theme's headphones look (whatever accessory it wears otherwise); nothing at all when
    /// the theme already wears headphones, so there's never a second pair.
    fn layers(theme: &CatTheme) -> Vec<Node> {
        if theme.accessory == Accessory::Headphones {
            return vec![];
        }
        let look = CatTheme {
            accessory: Accessory::Headphones,
            ..*theme
        };
        HeadphonesArt::layers(&look.palette())
    }
}

impl PropArt for HeadphonesDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        if self.look.as_ref().is_none_or(|(t, _)| t != theme) {
            self.look = Some((*theme, Shared::new(Self::layers(theme))));
        }
        let layers = match &self.look {
            Some((_, l)) => l.clone(),
            None => Shared::new(vec![]),
        };
        let t = LayerKit::scale(pose.shown, pose.shown, Self::ANCHOR)
            .concatenating(&LayerKit::translation(0.0, -Self::LIFT * pose.leaving));
        let group = Node::group(NodeId::new("headphones"), layers)
            .with_transform(transform(&t))
            .with_opacity((1.0 - pose.leaving) as f32);
        PropOutput {
            nodes: vec![(PropAnchor::Head, group)],
            ..PropOutput::default()
        }
    }
}
