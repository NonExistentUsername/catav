//! `CatKit/Render/HeadphonesArt.swift`: the headphones drawing, shared by the theme accessory and
//! the Headphones module's prop, so both look exactly alike. Canvas coordinates; colors from the
//! theme's palette.

use crate::display_list::{Node, NodeId, Paint, Stroke};
use crate::path::{Affine, MutablePath};
use crate::render::layer_kit::LayerKit;
use crate::theme::CatPalette;
use catav_core::geom::{Point, Rect};

pub struct HeadphonesArt;

impl HeadphonesArt {
    /// The headphones' layers, back to front: the band (an accent stroke with the main color on
    /// top), then each cup and its light.
    pub fn layers(p: &CatPalette) -> Vec<Node> {
        let mut out = Vec::new();
        let mut band = MutablePath::new();
        band.move_to(Point::new(68.5, 54.0));
        band.add_curve(
            Point::new(131.5, 54.0),
            Point::new(66.0, 22.0),
            Point::new(134.0, 22.0),
        );
        let band = band.path();
        let stroke = |color, width| {
            Some(Stroke {
                width,
                color,
                dash: None,
            })
        };
        if let Some(band) = band {
            out.push(Node::shape(
                NodeId::new("headphonesBandOuter"),
                band.clone(),
                None,
                stroke(p.accessory_accent, 5.0),
            ));
            out.push(Node::shape(
                NodeId::new("headphonesBandInner"),
                band,
                None,
                stroke(p.accessory_main, 3.6),
            ));
        }
        for (i, (x, angle)) in [(66.0, -0.25), (134.0, 0.25)].into_iter().enumerate() {
            let c = Point::new(x, 50.0);
            let r = Rect::new(c.x - 5.0, c.y - 8.0, 10.0, 16.0);
            let t = Affine::translation(c.x, c.y)
                .rotated(angle)
                .translated_by(-c.x, -c.y);
            let mut cup = MutablePath::new();
            cup.add_rounded_rect(r, 4.5, 5.0);
            if let Some(cup) = cup.copy_using(&t).path() {
                out.push(Node::shape(
                    NodeId::indexed("headphonesCup", i as u32),
                    cup,
                    Some(Paint::Solid(p.accessory_main)),
                    stroke(p.accessory_accent, 0.8),
                ));
            }
            if let Some(light) = LayerKit::ellipse(c, 1.1, 1.1).path() {
                out.push(Node::shape(
                    NodeId::indexed("headphonesLight", i as u32),
                    light,
                    Some(Paint::Solid(p.iris)),
                    None,
                ));
            }
        }
        out
    }
}
