//! `CatKit/Modules/Popcorn/TeaMug.swift`'s `TeaMugDrawing` (the prop, the mug's `cx` and the
//! paw's `grip` are `catav_core::modules::popcorn::tea_mug`).

use crate::color::RGBA;
use crate::display_list::{Mask, Node, NodeId};
use crate::path::MutablePath;
use crate::props::{gradient, line, mask_of, shape, solid};
use crate::render::layer_kit::{LayerKit, transform};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::{PropPose, PropsLayer};
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Size, Vector};
use catav_core::layout::CatLayout;
use catav_core::math::{max, min};
use catav_core::modules::popcorn::tea_mug::TeaMug;
use std::f64::consts::PI;

const ID: fn(&'static str) -> NodeId = NodeId::new;

/// A steam wisp's base, height, sway and weight (the signed-off draft), and its phase.
struct WispShape {
    x: f64,
    height: f64,
    sway: f64,
    width: f64,
    phase: f64,
}

const CX: f64 = TeaMug::CX;
const RIM_Y: f64 = 90.0;
const RX: f64 = 8.6;
const RY: f64 = 2.1;
const BASE_Y: f64 = 113.0;

const WISP_SHAPES: [WispShape; 3] = [
    WispShape {
        x: CX - 3.0,
        height: 11.0,
        sway: 2.2,
        width: 1.0,
        phase: 0.0,
    },
    WispShape {
        x: CX + 0.3,
        height: 17.0,
        sway: -2.8,
        width: 1.35,
        phase: 0.37,
    },
    WispShape {
        x: CX + 3.4,
        height: 13.0,
        sway: 2.6,
        width: 1.1,
        phase: 0.71,
    },
];

/// The winter tea mug: the art the user signed off (cream ceramic, a red band that wraps the
/// cylinder, a white snowflake, amber tea, three steam wisps), in the renderer's visual
/// language. Drawn twice: on the desk (scene) and in the left paw while a sip holds it. Colors
/// are fixed across themes.
///
/// Swift keeps two mugs and updates both each frame; their layers are the same function of the
/// fill and the clock, so here one mug is drawn and shown where the mug is.
pub struct TeaMugDrawing {
    mug: Mug,
    /// From the grip point to the resting left paw: where the held mug is drawn.
    shift: Vector,
}

impl TeaMugDrawing {
    pub const CX: f64 = CX;
    pub const RIM_Y: f64 = RIM_Y;
    pub const RX: f64 = RX;
    pub const RY: f64 = RY;
    pub const BASE_Y: f64 = BASE_Y;
    /// Pop-in scales about the base, at the keyboard's edge.
    pub const ANCHOR: Point = Point { x: CX, y: 108.0 };
    /// Where the paw grips the mug (the sip clip's reach point).
    pub const GRIP: Point = TeaMug::GRIP;

    pub fn new(layout: &CatLayout) -> TeaMugDrawing {
        TeaMugDrawing {
            mug: Mug::new(layout.canvas),
            shift: Vector::new(
                layout.rest_paw_l.x - Self::GRIP.x,
                layout.rest_paw_l.y - Self::GRIP.y,
            ),
        }
    }
}

impl PropArt for TeaMugDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        // Leaves behind the keyboard.
        let sink = pose.drop + PropsLayer::SLIDE_DISTANCE * pose.leaving * pose.leaving;
        let mug = self.mug.layers(pose.fill, pose.clock);
        let (rest, held) = if pose.holding {
            let held = Node::group(ID("teaMugHeldMug"), mug).with_transform(transform(
                &LayerKit::translation(self.shift.dx, self.shift.dy),
            ));
            (vec![], vec![held])
        } else {
            (mug, vec![])
        };
        let t = LayerKit::scale(pose.shown, pose.shown, Self::ANCHOR)
            .concatenating(&LayerKit::translation(0.0, sink));
        let rest = Node::group(ID("teaMug"), rest).with_transform(transform(&t));
        PropOutput {
            nodes: vec![
                (PropAnchor::Scene, rest),
                (PropAnchor::LeftPaw, Node::group(ID("teaMugHeld"), held)),
            ],
            ..PropOutput::default()
        }
    }
}

/// One mug: its layers built once; `layers` moves the tea level and the steam.
struct Mug {
    /// The handle, its shade and the inside: under the wall's shade.
    back: Vec<Node>,
    wall_shade: Option<tiny_skia::Path>,
    /// The body and the rim: over the tea.
    front: Vec<Node>,
    /// Each wisp's fade (`holder.mask`).
    fades: Vec<Option<Node>>,
}

impl Mug {
    fn new(c: Size) -> Mug {
        let (cx, rim_y, rx, ry) = (CX, RIM_Y, RX, RY);
        let mut back = vec![];
        // Handle, on the far (left) side: a ceramic loop behind the body's edge.
        let mut hp = MutablePath::new();
        hp.move_to(Point::new(cx - rx + 0.5, rim_y + 4.0));
        hp.add_curve(
            Point::new(cx - rx + 0.5, rim_y + 13.0),
            Point::new(cx - rx - 7.0, rim_y + 3.5),
            Point::new(cx - rx - 7.0, rim_y + 13.5),
        );
        back.extend(shape(
            ID("teaHandle"),
            &hp,
            None,
            line(RGBA::hex(0xE6D9C4, 1.0), 2.6),
        ));
        let mut hs = MutablePath::new();
        hs.move_to(Point::new(cx - rx - 4.6, rim_y + 6.5));
        hs.add_quad_curve(
            Point::new(cx - rx - 4.4, rim_y + 11.0),
            Point::new(cx - rx - 5.6, rim_y + 9.0),
        );
        back.extend(shape(
            ID("teaHandleShade"),
            &hs,
            None,
            line(RGBA::hex(0x5A4632, 0.22), 1.1),
        ));

        // Inside: the far inner wall, then the tea surface (lower as it runs low).
        back.extend(shape(
            ID("teaInside"),
            &LayerKit::ellipse(Point::new(cx, rim_y), rx - 0.5, ry - 0.3),
            solid(RGBA::hex(0xCFC0A8, 1.0)),
            None,
        ));
        let wall_shade = LayerKit::ellipse(Point::new(cx + 0.8, rim_y - 0.2), rx - 1.2, ry - 0.6);

        // Body: cream ceramic, a deep red band wrapping the cylinder with a white snowflake,
        // shading.
        let body_path = Self::body_path();
        let mut body = vec![];
        body.extend(shape(
            ID("teaCream"),
            &body_path,
            solid(RGBA::hex(0xF3EADB, 1.0)),
            None,
        ));
        let mut bp = MutablePath::new();
        let (band_top, band_bottom) = (rim_y + 4.2, rim_y + 8.8);
        for k in 0..=32 {
            let a = PI - k as f64 / 32.0 * PI;
            let pt = Point::new(cx + (rx + 0.5) * a.cos(), band_top + ry * a.sin());
            if k == 0 {
                bp.move_to(pt);
            } else {
                bp.add_line(pt);
            }
        }
        for k in 0..=32 {
            let a = k as f64 / 32.0 * PI;
            bp.add_line(Point::new(
                cx + (rx + 0.5) * a.cos(),
                band_bottom + ry * a.sin(),
            ));
        }
        bp.close_subpath();
        body.extend(shape(
            ID("teaBand"),
            &bp,
            solid(RGBA::hex(0xB5303A, 1.0)),
            None,
        ));
        let mut fp = MutablePath::new();
        let fc = Point::new(cx + 1.5, rim_y + 6.5 + ry * 0.95);
        for k in 0..6 {
            let a = k as f64 * PI / 3.0 + PI / 2.0;
            let tip = Point::new(fc.x + a.cos() * 1.8, fc.y + a.sin() * 1.8);
            fp.move_to(fc);
            fp.add_line(tip);
            let mid = Point::new(fc.x + a.cos() * 1.15, fc.y + a.sin() * 1.15);
            for side in [-1.0, 1.0] {
                let b = a + side * 0.75;
                fp.move_to(mid);
                fp.add_line(Point::new(mid.x + b.cos() * 0.65, mid.y + b.sin() * 0.65));
            }
        }
        body.extend(shape(
            ID("teaFlake"),
            &fp,
            None,
            line(RGBA::hex(0xFFF8EE, 1.0), 0.55),
        ));
        body.extend(gradient(
            ID("teaShade"),
            c,
            Point::new((cx - rx) / c.width, 0.5),
            Point::new((cx + rx) / c.width, 0.5),
            &[
                RGBA::hex(0xFFFFFF, 0.32),
                RGBA::hex(0xFFFFFF, 0.0),
                RGBA::hex(0x000000, 0.0),
                RGBA::hex(0x2E2016, 0.34),
            ],
            Some(&[0.0, 0.32, 0.58, 1.0]),
        ));
        body.extend(shape(
            ID("teaUnderRim"),
            &LayerKit::ellipse(Point::new(cx, rim_y + 1.1), rx, ry + 0.4),
            solid(RGBA::hex(0x4A3424, 0.14)),
            None,
        ));
        let mut front = vec![];
        if let Some(mask) = mask_of(ID("teaBody"), &body_path) {
            front.push(Node::group(ID("teaBody"), body).with_mask(mask));
        }

        // Rim: a light lip.
        front.extend(shape(
            ID("teaRim"),
            &LayerKit::ellipse(Point::new(cx, rim_y), rx, ry),
            None,
            line(RGBA::hex(0xFFFBF4, 1.0), 1.0),
        ));

        // Steam: three soft wisps, each fading as it rises.
        let fades = WISP_SHAPES
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let top = rim_y - 1.5 - w.height;
                gradient(
                    NodeId::indexed("teaSteamFade", i as u32),
                    c,
                    Point::new(0.5, (rim_y - 1.0) / c.height),
                    Point::new(0.5, top / c.height),
                    &[RGBA::hex(0xFFFFFF, 1.0), RGBA::hex(0xFFFFFF, 0.0)],
                    None,
                )
            })
            .collect();
        Mug {
            back,
            wall_shade: wall_shade.path(),
            front,
            fades,
        }
    }

    /// The mug at `fill` and `clock`: the tea level from the fill (gone when empty), and the
    /// steam swaying and breathing over time.
    fn layers(&self, fill: f64, clock: f64) -> Vec<Node> {
        let (cx, rim_y, rx, ry) = (CX, RIM_Y, RX, RY);
        let u = 1.0 - min(max(fill, 0.0), 1.0);
        let mut out = self.back.clone();
        out.extend(self.wall_shade.as_ref().map(|path| {
            Node::shape(
                ID("teaWallShade"),
                path.clone(),
                solid(RGBA::hex(0x8F7B62, 1.0)),
                None,
            )
            .with_opacity((0.25 + 0.3 * u) as f32)
        }));
        let surface_y = rim_y + 0.35 + 0.75 * u;
        let surface_rx = rx - 1.2 - 1.8 * u;
        let surface_ry = ry - 0.55 - 0.5 * u;
        let empty = fill <= 0.0;
        if !empty {
            out.extend(shape(
                ID("teaTea"),
                &LayerKit::ellipse(Point::new(cx + 0.6 * u, surface_y), surface_rx, surface_ry),
                solid(RGBA::hex(0x7A3E17, 1.0)),
                None,
            ));
            out.extend(shape(
                ID("teaShine"),
                &LayerKit::ellipse(
                    Point::new(cx - surface_rx * 0.35, surface_y - 0.2),
                    surface_rx * 0.3,
                    0.42,
                ),
                solid(RGBA::hex(0xD08A4A, 0.55)),
                None,
            ));
        }
        out.extend(self.front.iter().cloned());
        for (i, (w, fade)) in WISP_SHAPES.iter().zip(&self.fades).enumerate() {
            let phase = 2.0 * PI * (clock / 2.6 + w.phase);
            let sway = w.sway + 1.5 * phase.sin();
            let rise = 1.2 * (phase * 0.5).sin();
            let (x0, top) = (w.x, rim_y - 1.5 - w.height - rise);
            let mut path = MutablePath::new();
            path.move_to(Point::new(x0, rim_y - 1.5));
            path.add_curve(
                Point::new(x0 - sway * 0.4, top),
                Point::new(x0 + sway, rim_y - 1.5 - w.height * 0.35),
                Point::new(x0 - sway, rim_y - 1.5 - w.height * 0.7),
            );
            let wisp = shape(
                NodeId::indexed("teaWisp", i as u32),
                &path,
                None,
                line(RGBA::hex(0xFFFFFF, 0.55), w.width),
            )
            .map(|n| n.with_opacity((0.8 + 0.2 * (phase + 1.0).sin()) as f32));
            let holder = Node::group(
                NodeId::indexed("teaSteam", i as u32),
                wisp.into_iter().collect::<Vec<_>>(),
            );
            out.push(match fade {
                Some(f) => holder.with_mask(Mask::Shapes(vec![f.clone()].into())),
                None => holder,
            });
        }
        out
    }

    /// The mug's body: a straight cylinder (the rim oval's near half down to a base of the same
    /// width).
    fn body_path() -> MutablePath {
        let (cx, rim_y, rx, ry, base_y) = (CX, RIM_Y, RX, RY, BASE_Y);
        let mut p = MutablePath::new();
        for k in 0..=32 {
            let a = k as f64 / 32.0 * PI;
            let pt = Point::new(cx + rx * a.cos(), rim_y + ry * a.sin());
            if k == 0 {
                p.move_to(pt);
            } else {
                p.add_line(pt);
            }
        }
        p.add_line(Point::new(cx - rx, base_y - 2.0));
        p.add_quad_curve(
            Point::new(cx - rx + 2.0, base_y),
            Point::new(cx - rx, base_y),
        );
        p.add_line(Point::new(cx + rx - 2.0, base_y));
        p.add_quad_curve(
            Point::new(cx + rx, base_y - 2.0),
            Point::new(cx + rx, base_y),
        );
        p.close_subpath();
        p
    }
}
