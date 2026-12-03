//! `CatKit/Render/AccessoryLayers.swift`: the theme's accessories. Headphones and glasses ride on
//! the head; the scarf and the bow tie sit at the neck.

use crate::color::RGBA;
use crate::display_list::{Mask, Node, NodeId, Paint, Stroke};
use crate::path::{Affine, MutablePath};
use crate::render::cat_renderer::CatRenderer;
use crate::render::headphones_art::HeadphonesArt;
use crate::render::layer_kit::LayerKit;
use crate::theme::{Accessory, CatPalette};
use catav_core::geom::{Point, Rect};
use catav_core::layout::CatLayout;

/// The accessory's layers: `head` goes in the head group (over the whiskers), `neck` in the body
/// group. Rebuilt whenever the palette changes, as Swift rebuilds its sublayers.
#[derive(Clone, Debug)]
pub struct AccessoryLayers {
    layout: CatLayout,
    pub head: Vec<Node>,
    pub neck: Vec<Node>,
}

fn solid(c: RGBA) -> Option<Paint> {
    Some(Paint::Solid(c))
}

fn line(color: RGBA, width: f32) -> Option<Stroke> {
    Some(Stroke {
        width,
        color,
        dash: None,
    })
}

fn shape(
    name: &'static str,
    path: &MutablePath,
    fill: Option<Paint>,
    stroke: Option<Stroke>,
) -> Option<Node> {
    Some(Node::shape(NodeId::new(name), path.path()?, fill, stroke))
}

impl AccessoryLayers {
    pub fn new(layout: CatLayout) -> AccessoryLayers {
        AccessoryLayers {
            layout,
            head: vec![],
            neck: vec![],
        }
    }

    pub fn apply(&mut self, accessory: Accessory, p: &CatPalette) {
        self.head.clear();
        self.neck.clear();
        match accessory {
            Accessory::None => {}
            Accessory::Headphones => self.head = HeadphonesArt::layers(p),
            Accessory::Glasses => self.build_glasses(p),
            Accessory::Scarf => self.build_scarf(p),
            Accessory::BowTie => self.build_bow_tie(p),
        }
    }

    fn build_glasses(&mut self, p: &CatPalette) {
        let (eye_l, eye_r) = (self.layout.eye_l, self.layout.eye_r);
        let mut frame = MutablePath::new();
        frame.add_path(&LayerKit::ellipse(eye_l, 7.6, 7.4), &Affine::IDENTITY);
        frame.add_path(&LayerKit::ellipse(eye_r, 7.6, 7.4), &Affine::IDENTITY);
        frame.move_to(Point::new(eye_l.x + 7.6, eye_l.y - 1.0));
        frame.add_quad_curve(
            Point::new(eye_r.x - 7.6, eye_r.y - 1.0),
            Point::new(100.0, eye_l.y - 4.0),
        );
        let mut lenses = MutablePath::new();
        lenses.add_path(&LayerKit::ellipse(eye_l, 7.0, 6.8), &Affine::IDENTITY);
        lenses.add_path(&LayerKit::ellipse(eye_r, 7.0, 6.8), &Affine::IDENTITY);
        self.head.extend(shape(
            "glassesLens",
            &lenses,
            solid(RGBA::gray(1.0, 0.07)),
            None,
        ));
        self.head.extend(shape(
            "glassesFrame",
            &frame,
            None,
            line(p.accessory_main, 1.3),
        ));
    }

    fn build_scarf(&mut self, p: &CatPalette) {
        // Wraps the neck (x ≈ 79–121) and is masked to the body so the ends tuck behind it.
        let pt = Point::new;
        let mut band = MutablePath::new();
        band.move_to(pt(78.5, 86.5));
        band.add_quad_curve(pt(121.5, 86.5), pt(100.0, 97.0));
        band.add_line(pt(121.0, 93.5));
        band.add_quad_curve(pt(79.0, 93.5), pt(100.0, 105.0));
        band.close_subpath();
        let mut fold = MutablePath::new();
        fold.move_to(pt(79.0, 92.0));
        fold.add_quad_curve(pt(121.0, 92.0), pt(100.0, 103.0));
        let mut tail = MutablePath::new();
        tail.move_to(pt(103.5, 98.0));
        tail.add_line(pt(110.0, 97.0));
        tail.add_line(pt(111.5, 109.0));
        tail.add_line(pt(104.5, 110.0));
        tail.close_subpath();
        let mut knot = MutablePath::new();
        knot.add_rounded_rect(Rect::new(98.5, 94.5, 8.0, 5.5), 2.0, 2.0);
        let parts: Vec<Node> = [
            shape("scarfTail", &tail, solid(p.accessory_accent), None),
            shape("scarfBand", &band, solid(p.accessory_main), None),
            shape("scarfFold", &fold, None, line(p.accessory_accent, 1.0)),
            shape("scarfKnot", &knot, solid(p.accessory_accent), None),
        ]
        .into_iter()
        .flatten()
        .collect();
        // `body.union(body.copy(strokingWithWidth: 1.6))`: the body filled and stroked 1.6 wide
        // (round caps and joins) cover the same pixels as that union.
        let black = RGBA::gray(0.0, 1.0);
        let mask = Node::shape(
            NodeId::new("scarfMask"),
            CatRenderer::body_path(),
            solid(black),
            line(black, 1.6),
        );
        self.neck.push(
            Node::group(NodeId::new("scarf"), parts).with_mask(Mask::Shapes(vec![mask].into())),
        );
    }

    fn build_bow_tie(&mut self, p: &CatPalette) {
        let c = Point::new(100.0, 93.0);
        let pt = Point::new;
        let mut wings = MutablePath::new();
        wings.move_to(c);
        wings.add_quad_curve(pt(c.x - 10.0, c.y - 5.5), pt(c.x - 4.0, c.y - 5.0));
        wings.add_quad_curve(pt(c.x - 10.0, c.y + 5.5), pt(c.x - 12.0, c.y));
        wings.add_quad_curve(c, pt(c.x - 4.0, c.y + 5.0));
        wings.add_quad_curve(pt(c.x + 10.0, c.y - 5.5), pt(c.x + 4.0, c.y - 5.0));
        wings.add_quad_curve(pt(c.x + 10.0, c.y + 5.5), pt(c.x + 12.0, c.y));
        wings.add_quad_curve(c, pt(c.x + 4.0, c.y + 5.0));
        let mut knot = MutablePath::new();
        knot.add_rounded_rect(Rect::new(c.x - 2.6, c.y - 3.0, 5.2, 6.0), 1.6, 1.6);
        self.neck.extend(shape(
            "bowTieWings",
            &wings,
            solid(p.accessory_main),
            line(p.accessory_accent, 0.6),
        ));
        self.neck
            .extend(shape("bowTieKnot", &knot, solid(p.accessory_accent), None));
    }
}
