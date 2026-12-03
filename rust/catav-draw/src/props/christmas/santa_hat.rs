//! `CatKit/Modules/Christmas/SantaHat.swift`'s `SantaHatDrawing` (the prop is
//! `catav_core::modules::christmas::santa_hat`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId, Nodes, Shared};
use crate::path::{Affine, MutablePath};
use crate::props::{line, masked_gradient, shape, solid};
use crate::render::layer_kit::{LayerKit, transform};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Size};
use catav_core::layout::CatLayout;
use std::f64::consts::PI;

const ID: fn(&'static str) -> NodeId = NodeId::new;

/// The signed-off Santa hat: a red cone flopping to the right with a fold, a soft arched fur brim
/// with a shadow, and a pom-pom; lit from the upper left. Pops in about the brim; leaves by
/// lifting and fading.
pub struct SantaHatDrawing {
    /// The hat's layers, which never change.
    hat: Nodes,
}

impl SantaHatDrawing {
    pub const ANCHOR: Point = Point { x: 100.0, y: 37.0 };
    pub const LIFT: f64 = 8.0;

    pub fn new(layout: &CatLayout) -> SantaHatDrawing {
        SantaHatDrawing {
            hat: Shared::new(Self::hat(layout.canvas)),
        }
    }

    pub fn hat(c: Size) -> Vec<Node> {
        let pt = Point::new;
        let mut g = vec![];
        // Cone: from the brim up and over to a drooping tip on the right.
        let mut cone = MutablePath::new();
        cone.move_to(pt(83.0, 39.0));
        cone.add_curve(pt(118.0, 9.0), pt(84.0, 22.0), pt(100.0, 8.0));
        cone.add_quad_curve(pt(128.0, 17.0), pt(126.0, 9.0));
        cone.add_curve(pt(118.0, 35.5), pt(120.0, 18.0), pt(116.0, 26.0));
        cone.close_subpath();
        g.extend(shape(
            ID("hatCone"),
            &cone,
            solid(RGBA::hex(0xC72F38, 1.0)),
            None,
        ));
        g.extend(masked_gradient(
            ID("hatShade"),
            c,
            pt(85.0 / c.width, 15.0 / c.height),
            pt(125.0 / c.width, 38.0 / c.height),
            &[
                RGBA::hex(0xFFFFFF, 0.22),
                RGBA::hex(0xFFFFFF, 0.0),
                RGBA::hex(0x000000, 0.0),
                RGBA::hex(0x5A0E14, 0.42),
            ],
            Some(&[0.0, 0.3, 0.55, 1.0]),
            &cone,
        ));
        // A soft fold where the tip droops.
        let mut fp = MutablePath::new();
        fp.move_to(pt(112.0, 13.5));
        fp.add_quad_curve(pt(119.0, 20.0), pt(118.0, 14.0));
        g.extend(shape(
            ID("hatFold"),
            &fp,
            None,
            line(RGBA::hex(0x7E1820, 0.45), 0.9),
        ));
        // Brim: fluffy fur, tilted with the head's top, with a soft shadow under it.
        let mut sp = MutablePath::new();
        sp.move_to(pt(80.0, 41.5));
        sp.add_quad_curve(pt(121.0, 38.5), pt(100.0, 37.8));
        sp.add_line(pt(121.0, 41.5));
        sp.add_quad_curve(pt(80.0, 44.5), pt(100.0, 41.0));
        sp.close_subpath();
        g.extend(shape(
            ID("hatBrimShadow"),
            &sp,
            solid(RGBA::hex(0x2A1E1A, 0.28)),
            None,
        ));
        // One soft band arched over the head, with a gently tufted edge (not separate balls).
        let edge = |u: f64, top: bool| -> Point {
            let x = 80.0 + 41.0 * u;
            // follows the head's curve
            let arch = -2.6 * (u * PI).sin();
            // the hat sits a little to the right
            let tilt = -3.2 * u;
            // small fluffy waves
            let tuft = (if top { -1.0 } else { 1.0 }) * 0.55 * (u * 34.0).sin();
            pt(
                x,
                38.4 + arch + tilt + (if top { -3.1 } else { 3.1 }) + tuft,
            )
        };
        let mut fur = MutablePath::new();
        fur.move_to(edge(0.0, true));
        for k in 1..=60 {
            fur.add_line(edge(k as f64 / 60.0, true));
        }
        fur.add_quad_curve(edge(1.0, false), pt(124.5, 34.2));
        for k in (0..=59).rev() {
            fur.add_line(edge(k as f64 / 60.0, false));
        }
        fur.add_quad_curve(edge(0.0, true), pt(76.5, 38.4));
        fur.close_subpath();
        g.extend(shape(
            ID("hatFur"),
            &fur,
            solid(RGBA::hex(0xF6F1E8, 1.0)),
            None,
        ));
        g.extend(masked_gradient(
            ID("hatFurShade"),
            c,
            pt(0.5, 33.0 / c.height),
            pt(0.5, 42.0 / c.height),
            &[
                RGBA::hex(0xFFFFFF, 0.35),
                RGBA::hex(0xFFFFFF, 0.0),
                RGBA::hex(0x8C8074, 0.35),
            ],
            Some(&[0.0, 0.45, 1.0]),
            &fur,
        ));
        // Pom-pom: a few overlapping puffs.
        let mut pp = MutablePath::new();
        for (dx, dy, r) in [
            (0.0, 0.0, 4.2),
            (-2.2, -1.6, 2.8),
            (2.3, -1.2, 2.7),
            (1.6, 2.2, 2.6),
            (-2.0, 1.9, 2.5),
        ] {
            pp.add_path(
                &LayerKit::ellipse(pt(129.0 + dx, 18.0 + dy), r, r * 0.95),
                &Affine::IDENTITY,
            );
        }
        g.extend(shape(
            ID("hatPom"),
            &pp,
            solid(RGBA::hex(0xF8F4EC, 1.0)),
            None,
        ));
        g.extend(masked_gradient(
            ID("hatPomShade"),
            c,
            pt(125.0 / c.width, 13.0 / c.height),
            pt(133.0 / c.width, 23.0 / c.height),
            &[
                RGBA::hex(0xFFFFFF, 0.5),
                RGBA::hex(0xFFFFFF, 0.0),
                RGBA::hex(0x8A7F74, 0.4),
            ],
            Some(&[0.0, 0.45, 1.0]),
            &pp,
        ));
        g
    }
}

impl PropArt for SantaHatDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let t = LayerKit::scale(pose.shown, pose.shown, Self::ANCHOR)
            .concatenating(&LayerKit::translation(0.0, -Self::LIFT * pose.leaving));
        let hat = Node::group(ID("santaHat"), self.hat.clone())
            .with_transform(transform(&t))
            .with_opacity((1.0 - pose.leaving) as f32);
        PropOutput {
            nodes: vec![(PropAnchor::Head, hat)],
            ..PropOutput::default()
        }
    }
}
