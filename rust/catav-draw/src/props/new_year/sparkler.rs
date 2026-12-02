//! `CatKit/Modules/NewYear/Sparkler.swift`'s `SparklerDrawing` (the prop and the `holdSparkler`
//! activity are `catav_core::modules::new_year::sparkler`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId};
use crate::path::MutablePath;
use crate::props::{line, shape, solid};
use crate::render::layer_kit::{LayerKit, transform};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Vector};
use catav_core::layout::CatLayout;
use catav_core::random::Random;
use std::f64::consts::PI;

const ID: fn(&'static str) -> NodeId = NodeId::new;

/// The sparks' strokes: color and width, in drawing order (`outer`, `forks`, `inner`, `stars`).
const SPARKS: [(&str, u32, f64); 4] = [
    ("sparksOuter", 0xFF9A3C, 0.4),
    ("sparksForks", 0xFFB04A, 0.3),
    ("sparksInner", 0xFFF3C4, 0.5),
    ("sparksStars", 0xFFE7A0, 0.3),
];

/// The approved sparkler: a bare wire handle, the rough coating, a white-hot burning point with a
/// warm glow, forked sparks that flicker (new ones every 1/16 s, from the clock: the same frame
/// always has the same sparks), and the spent grey wire above.
pub struct SparklerDrawing {
    /// The wire, the coating and the glow: under the sparks.
    under: Vec<Node>,
    /// The burning point: over them.
    core: Option<Node>,
    burn: Point,
    /// The 1/16-s frame the sparks are from (−1 before the first draw).
    frame: i64,
    /// The sparks' paths, in `SPARKS` order: none before the first flicker.
    sparks: [Option<MutablePath>; 4],
}

impl SparklerDrawing {
    pub fn new(layout: &CatLayout) -> SparklerDrawing {
        let paw = layout.rest_paw_r;
        let a = Point::new(paw.x + 1.2, paw.y - 2.6);
        let z = Point::new(paw.x + 23.0, paw.y - 33.0);
        let at = |t: f64| Point::new(a.x + (z.x - a.x) * t, a.y + (z.y - a.y) * t);
        let mut under = vec![];
        let mut stick = |id: &'static str, t0: f64, t1: f64, hex: u32, w: f64, alpha: f64| {
            let mut p = MutablePath::new();
            p.move_to(at(t0));
            p.add_line(at(t1));
            under.extend(shape(ID(id), &p, None, line(RGBA::hex(hex, alpha), w)));
        };
        let b = 0.72;
        let burn = at(b);
        stick("sparklerHandle", 0.0, 0.42, 0x9BA1A8, 0.75, 1.0);
        stick("sparklerCoating", 0.42, b, 0x5C4F46, 1.75, 1.0);
        stick("sparklerGrain", 0.44, b - 0.02, 0x7A6B60, 0.5, 0.6);
        stick("sparklerEmber", b, b + 0.07, 0xD9521E, 0.7, 1.0);
        stick("sparklerSpent", b + 0.07, 1.0, 0x8D8D8D, 0.55, 1.0);
        under.extend(shape(
            ID("sparklerGlow1"),
            &LayerKit::ellipse(burn, 10.0, 10.0),
            solid(RGBA::hex(0xFFB347, 0.12)),
            None,
        ));
        under.extend(shape(
            ID("sparklerGlow2"),
            &LayerKit::ellipse(burn, 5.2, 5.2),
            solid(RGBA::hex(0xFFC870, 0.26)),
            None,
        ));
        let core = shape(
            ID("sparklerCore"),
            &LayerKit::ellipse(burn, 1.7, 1.7),
            solid(RGBA::hex(0xFFFDF2, 1.0)),
            line(RGBA::hex(0xFFE38A, 0.9), 0.5),
        );
        SparklerDrawing {
            under,
            core,
            burn,
            frame: -1,
            sparks: [None, None, None, None],
        }
    }

    /// Twenty forked sparks in fresh directions and lengths.
    fn flicker(&mut self, seed: u64) {
        let mut rng = Random::new(seed.wrapping_add(2032));
        let b = self.burn;
        let (mut i, mut o, mut fk, mut st) = (
            MutablePath::new(),
            MutablePath::new(),
            MutablePath::new(),
            MutablePath::new(),
        );
        for n in 0..20 {
            let ang = n as f64 / 20.0 * 2.0 * PI + rng.in_closed(-0.15..=0.15);
            let len = rng.in_closed(4.5..=10.5);
            let kink = rng.in_closed(-0.5..=0.5);
            let dir = Vector::new(ang.cos(), ang.sin());
            let perp = Vector::new(-ang.sin(), ang.cos());
            let p = |f: f64, k: f64| {
                Point::new(
                    b.x + dir.dx * len * f + perp.dx * k,
                    b.y + dir.dy * len * f + perp.dy * k,
                )
            };
            i.move_to(p(0.12, 0.0));
            i.add_line(p(0.5, kink));
            o.move_to(p(0.5, kink));
            o.add_line(p(1.0, kink * 0.3));
            let fa = ang + if n % 2 == 0 { 0.6 } else { -0.6 };
            let fl = len * 0.3;
            let f0 = p(0.66, kink * 0.8);
            fk.move_to(f0);
            fk.add_line(Point::new(f0.x + fa.cos() * fl, f0.y + fa.sin() * fl));
            if n % 3 == 0 {
                let (e, r) = (p(1.08, 0.0), 0.8);
                st.move_to(Point::new(e.x - r, e.y));
                st.add_line(Point::new(e.x + r, e.y));
                st.move_to(Point::new(e.x, e.y - r));
                st.add_line(Point::new(e.x, e.y + r));
            }
        }
        // In `SPARKS` order: outer, forks, inner, stars.
        self.sparks = [Some(o), Some(fk), Some(i), Some(st)];
    }
}

impl PropArt for SparklerDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        clock: f64,
    ) -> PropOutput {
        let f = (clock * 16.0) as i64;
        if f != self.frame {
            self.frame = f;
            self.flicker(f as u64);
        }
        let mut layers = self.under.clone();
        for (k, (id, hex, w)) in SPARKS.iter().enumerate() {
            if let Some(path) = &self.sparks[k] {
                layers.extend(shape(ID(id), path, None, line(RGBA::hex(*hex, 1.0), *w)));
            }
        }
        layers.extend(self.core.clone());
        let group = Node::group(ID("sparkler"), layers)
            .with_transform(transform(&LayerKit::scale(
                pose.shown, pose.shown, self.burn,
            )))
            .with_opacity((1.0 - pose.leaving) as f32);
        PropOutput {
            nodes: vec![(PropAnchor::RightPaw, group)],
            ..PropOutput::default()
        }
    }
}
