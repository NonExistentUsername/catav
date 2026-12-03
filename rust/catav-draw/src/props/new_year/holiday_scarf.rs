//! `CatKit/Modules/NewYear/HolidayScarf.swift`'s `HolidayScarfDrawing` (the prop is
//! `catav_core::modules::new_year::holiday_scarf`).

use crate::color::RGBA;
use crate::display_list::{Mask, Node, NodeId, Nodes, Shared};
use crate::path::{Affine, MutablePath};
use crate::props::{line, mask_of, masked_gradient, shape, solid};
use crate::render::cat_renderer::CatRenderer;
use crate::render::layer_kit::{LayerKit, transform};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Rect, Size};
use catav_core::layout::CatLayout;
use std::f64::consts::PI;

const ID: fn(&'static str) -> NodeId = NodeId::new;

/// The approved scarf: red, with a white Fair Isle band of green diamonds, a row of tiny
/// snowflakes, knit stitches, ribbed edges, a soft sheen from the upper left, a knot and a
/// striped tail down the chest. Pops in about the knot; leaves by fading.
///
/// Its one part is at the neck, so while its prop is shown (leaving too) it stands in for the
/// theme's scarf or bow tie: every draw returns it, faded to nothing or not.
pub struct HolidayScarfDrawing {
    /// The scarf's layers, which never change.
    scarf: Nodes,
    /// The body and a 1.6-wide band around it, which the scarf is cut to.
    mask: Mask,
}

impl HolidayScarfDrawing {
    pub const KNOT: Point = Point { x: 100.0, y: 97.0 };

    pub fn new(layout: &CatLayout) -> HolidayScarfDrawing {
        HolidayScarfDrawing {
            scarf: Shared::new(Self::scarf(layout.canvas)),
            mask: Self::mask(),
        }
    }

    /// `bodyPath.union(bodyPath.copy(strokingWithWidth: 1.6, lineCap: .round, lineJoin: .round))`:
    /// the body filled and stroked 1.6 wide in one mask covers what that union covers.
    fn mask() -> Mask {
        let black = RGBA::gray(0.0, 1.0);
        Mask::Shapes(
            vec![Node::shape(
                ID("holidayScarfMask"),
                CatRenderer::body_path(),
                solid(black),
                line(black, 1.6),
            )]
            .into(),
        )
    }

    /// A knitted holiday scarf on the theme scarf's wrap: red with a white Fair Isle band of
    /// green diamonds, a row of tiny snowflakes, knit stitches, a knot and a striped tail down
    /// the chest.
    pub fn scarf(c: Size) -> Vec<Node> {
        let (red, deep, cream, green): (u32, u32, u32, u32) =
            (0xB9222D, 0x781019, 0xF5EFE4, 0x1D7A3D);
        let pt = Point::new;
        let top = (pt(78.5, 86.5), pt(100.0, 97.0), pt(121.5, 86.5));
        let bot = (pt(79.0, 93.5), pt(100.0, 105.0), pt(121.0, 93.5));
        let mix = |a: Point, b: Point, f: f64| pt(a.x + (b.x - a.x) * f, a.y + (b.y - a.y) * f);
        let row = |f: f64| {
            (
                mix(top.0, bot.0, f),
                mix(top.1, bot.1, f),
                mix(top.2, bot.2, f),
            )
        };
        let at = |f: f64, t: f64| {
            let (r, u) = (row(f), 1.0 - t);
            pt(
                u * u * r.0.x + 2.0 * u * t * r.1.x + t * t * r.2.x,
                u * u * r.0.y + 2.0 * u * t * r.1.y + t * t * r.2.y,
            )
        };
        let strip = |f0: f64, f1: f64| {
            let (a, b) = (row(f0), row(f1));
            let mut p = MutablePath::new();
            p.move_to(a.0);
            p.add_quad_curve(a.2, a.1);
            p.add_line(b.2);
            p.add_quad_curve(b.0, b.1);
            p.close_subpath();
            p
        };
        let mut g = vec![];

        // The tail first, so the wrap and knot overlap its top.
        let mut tail_path = MutablePath::new();
        tail_path.move_to(pt(97.2, 98.5));
        tail_path.add_line(pt(105.2, 98.2));
        tail_path.add_quad_curve(pt(106.4, 109.0), pt(106.2, 103.5));
        tail_path.add_line(pt(96.6, 109.4));
        tail_path.add_quad_curve(pt(97.2, 98.5), pt(96.4, 103.8));
        tail_path.close_subpath();
        g.extend(shape(
            ID("scarfTail"),
            &tail_path,
            solid(RGBA::hex(red, 1.0)),
            line(RGBA::hex(deep, 0.7), 0.4),
        ));
        let mut tail_bands = MutablePath::new();
        tail_bands.add_rect(Rect::new(96.0, 102.6, 11.0, 2.6));
        if let (Some(n), Some(m)) = (
            shape(
                ID("scarfTailBand"),
                &tail_bands,
                solid(RGBA::hex(cream, 1.0)),
                None,
            ),
            mask_of(ID("scarfTailBandMask"), &tail_path),
        ) {
            g.push(n.with_mask(m));
        }
        let mut tail_green = MutablePath::new();
        tail_green.add_rect(Rect::new(96.0, 106.0, 11.0, 0.9));
        if let (Some(n), Some(m)) = (
            shape(
                ID("scarfTailGreen"),
                &tail_green,
                solid(RGBA::hex(green, 1.0)),
                None,
            ),
            mask_of(ID("scarfTailGreenMask"), &tail_path),
        ) {
            g.push(n.with_mask(m));
        }
        g.extend(Self::snowflake(
            ID("scarfTailFlake"),
            pt(101.5, 103.9),
            1.05,
            RGBA::hex(green, 1.0),
        ));

        // The wrap.
        g.extend(shape(
            ID("scarfBand"),
            &strip(0.0, 1.0),
            solid(RGBA::hex(red, 1.0)),
            None,
        ));
        g.extend(shape(
            ID("scarfFairIsle"),
            &strip(0.42, 0.7),
            solid(RGBA::hex(cream, 1.0)),
            None,
        ));
        let (mut diamonds, mut dots) = (MutablePath::new(), MutablePath::new());
        for k in 0..15 {
            let t = 0.05 + k as f64 * 0.064;
            let p = at(0.56, t);
            if k % 2 == 0 {
                diamonds.move_to(pt(p.x, p.y - 0.85));
                diamonds.add_line(pt(p.x + 0.85, p.y));
                diamonds.add_line(pt(p.x, p.y + 0.85));
                diamonds.add_line(pt(p.x - 0.85, p.y));
                diamonds.close_subpath();
            } else {
                dots.add_path(&LayerKit::ellipse(p, 0.38, 0.38), &Affine::IDENTITY);
            }
        }
        g.extend(shape(
            ID("scarfDiamonds"),
            &diamonds,
            solid(RGBA::hex(green, 1.0)),
            None,
        ));
        g.extend(shape(
            ID("scarfDots"),
            &dots,
            solid(RGBA::hex(red, 1.0)),
            None,
        ));
        for k in 0..7 {
            let t = 0.1 + k as f64 * 0.133;
            g.extend(Self::snowflake(
                NodeId::indexed("scarfFlake", k),
                at(0.86, t),
                0.8,
                RGBA::hex(cream, 0.95),
            ));
        }
        // Knit stitches on the red rows.
        let mut knit = MutablePath::new();
        for f in [0.18, 0.3] {
            let mut t = 0.03;
            while t < 0.98 {
                let p = at(f, t);
                knit.move_to(pt(p.x - 0.55, p.y - 0.4));
                knit.add_line(pt(p.x, p.y + 0.45));
                knit.add_line(pt(p.x + 0.55, p.y - 0.4));
                t += 0.045;
            }
        }
        g.extend(shape(
            ID("scarfKnit"),
            &knit,
            None,
            line(RGBA::hex(deep, 0.45), 0.3),
        ));
        // Ribbed edges.
        let mut edges = MutablePath::new();
        edges.move_to(bot.0);
        edges.add_quad_curve(bot.2, bot.1);
        g.extend(shape(
            ID("scarfEdges"),
            &edges,
            None,
            line(RGBA::hex(deep, 0.75), 0.55),
        ));
        // Light from the upper left: a soft sheen across the wrap, darker toward the right and
        // under the chin.
        g.extend(masked_gradient(
            ID("scarfSheen"),
            c,
            pt(0.39, 0.5),
            pt(0.61, 0.5),
            &[
                RGBA::hex(0xFFFFFF, 0.14),
                RGBA::hex(0xFFFFFF, 0.0),
                RGBA::hex(0x000000, 0.18),
            ],
            None,
            &strip(0.0, 1.0),
        ));

        // The knot.
        let knot_rect = Rect::new(97.4, 94.2, 9.4, 6.0);
        let mut knot = MutablePath::new();
        knot.add_rounded_rect(knot_rect, 2.4, 2.4);
        g.extend(shape(
            ID("scarfKnot"),
            &knot,
            solid(RGBA::hex(red, 1.0)),
            line(RGBA::hex(deep, 0.8), 0.45),
        ));
        let mut ks = MutablePath::new();
        ks.add_rounded_rect(Rect::new(97.6, 96.4, 9.0, 1.6), 0.5, 0.5);
        g.extend(shape(
            ID("scarfKnotStripe"),
            &ks,
            solid(RGBA::hex(cream, 1.0)),
            None,
        ));
        let mut kf = MutablePath::new();
        kf.move_to(pt(99.6, 94.6));
        kf.add_quad_curve(pt(100.2, 99.8), pt(98.8, 97.2));
        g.extend(shape(
            ID("scarfKnotFold"),
            &kf,
            None,
            line(RGBA::hex(deep, 0.55), 0.35),
        ));
        g
    }

    /// A tiny six-armed snowflake: three strokes through `p`.
    pub fn snowflake(id: NodeId, p: Point, r: f64, color: RGBA) -> Option<Node> {
        let mut path = MutablePath::new();
        for k in 0..3 {
            let a = k as f64 * PI / 3.0 + PI / 2.0;
            path.move_to(Point::new(p.x - a.cos() * r, p.y - a.sin() * r));
            path.add_line(Point::new(p.x + a.cos() * r, p.y + a.sin() * r));
        }
        shape(id, &path, None, line(color, 0.28))
    }
}

impl PropArt for HolidayScarfDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let s = pose.shown;
        let scarf = Node::group(ID("holidayScarf"), self.scarf.clone())
            .with_mask(self.mask.clone())
            .with_transform(transform(&LayerKit::scale(s, s, Self::KNOT)))
            .with_opacity((1.0 - pose.leaving) as f32);
        PropOutput {
            nodes: vec![(PropAnchor::Neck, scarf)],
            ..PropOutput::default()
        }
    }
}
