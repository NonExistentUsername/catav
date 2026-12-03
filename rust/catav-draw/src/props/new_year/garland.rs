//! `CatKit/Modules/NewYear/Garland.swift`'s `GarlandDrawing` (the prop is
//! `catav_core::modules::new_year::garland`, its lights `garland_lights`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId, Nodes, Path, Shared};
use crate::path::{Affine, MutablePath};
use crate::props::{dashed, line, presence, solid};
use crate::render::layer_kit::LayerKit;
use crate::render::memo::SharedList;
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Rect, Vector};
use catav_core::math::{max, min};
use catav_core::modules::new_year::garland_lights::GarlandLights;
use catav_core::random::Random;
use std::f64::consts::PI;

const ID: fn(&'static str) -> NodeId = NodeId::new;

/// One bulb's colors, as `recolor` sets them.
#[derive(Clone, Copy, Debug)]
struct Look {
    /// The halo's outer and inner discs.
    halo_outer: RGBA,
    halo_inner: RGBA,
    body_fill: RGBA,
    body_stroke: RGBA,
    core: RGBA,
}

/// One bulb's paths and what its layers show.
struct Bulb {
    /// The halo (under the wire): outer and inner discs.
    outer: Option<Shared<Path>>,
    inner: Option<Shared<Path>>,
    /// The glass, which the dimmer darkens when unlit.
    body: Option<Shared<Path>>,
    core: Option<Shared<Path>>,
    /// The brightness its layers show (−1 before the first draw).
    shown: f64,
    /// The halo's, the core's and the dimmer's layer opacities (1 until first set).
    glow_opacity: f32,
    core_opacity: f32,
    dimmer_opacity: f32,
}

/// The approved garland: a dark green twisted wire around the keyboard (swags in the back
/// bezel, down the sides, deeper swags onto the desk in front) with mini bulbs about every 7
/// units, each with its glass, a hot core and a soft halo on the keyboard. A bulb's light (halo
/// and core) and its unlit dimming follow its brightness, but only once it has moved more than
/// 0.02 from what the bulb shows, so what is drawn depends on the frames drawn before.
pub struct GarlandDrawing {
    /// The wire's bounds (tests).
    route_bounds: Rect,
    bulbs: Vec<Bulb>,
    /// The bulbs' colors (`recolor`), none before the first draw.
    looks: Vec<Look>,
    variant: i64,
    /// The wire's shadow and the strand (wire, twist, sockets), which never change.
    shadow: Option<Node>,
    strand: Node,
    /// Each bulb's parts in its colors, made again when they change (`recolor`); only their
    /// opacities change between frames.
    parts: Vec<BulbParts>,
    /// The halos' and the glass's lists as last drawn.
    halos: SharedList,
    glass: SharedList,
}

/// One bulb's shapes in its colors: the halo's discs, the glass, the dimmer and the core (each
/// a list of the one shape its opacity group holds).
struct BulbParts {
    glow: Nodes,
    body: Option<Node>,
    dimmer: Option<Nodes>,
    core: Option<Nodes>,
}

impl GarlandDrawing {
    pub fn new(scene: &PropScene) -> GarlandDrawing {
        let pts = Self::route(scene.keyboard);
        let mut wire = MutablePath::new();
        wire.add_lines(&pts);
        let route_bounds = bounding_box(&pts);
        let mut sockets = MutablePath::new();
        let mut bulbs = vec![];
        let shared = |p: &MutablePath| p.path().map(Shared::new);
        for (p, angle) in Self::place(&pts, scene.keyboard) {
            let t = Affine::translation(p.x, p.y).rotated(angle);
            let mid = t.apply(Point::new(0.0, 2.8));
            let mut core = MutablePath::new();
            core.add_ellipse(Rect::new(-0.62, 1.7, 0.95, 2.2));
            let mut socket = MutablePath::new();
            socket.add_rounded_rect(Rect::new(-0.75, -0.2, 1.5, 1.45), 0.35, 0.35);
            sockets.add_path(&socket.copy_using(&t), &Affine::IDENTITY);
            bulbs.push(Bulb {
                outer: shared(&LayerKit::ellipse(mid, 4.6, 4.6)),
                inner: shared(&LayerKit::ellipse(mid, 2.9, 2.9)),
                body: shared(&Self::drop().copy_using(&t)),
                core: shared(&core.copy_using(&t)),
                shown: -1.0,
                glow_opacity: 1.0,
                core_opacity: 1.0,
                dimmer_opacity: 1.0,
            });
        }
        // The wire, its shadow and the sockets never change: static.
        let shadow = shape(
            ID("garlandShadow"),
            shared(&wire.copy_using(&Affine::translation(0.3, 0.9))),
            None,
            line(RGBA::hex(0x000000, 0.28), 0.9),
        )
        .map(Node::as_static);
        let wire = shared(&wire);
        let mut strand = vec![];
        strand.extend(shape(
            ID("garlandWire"),
            wire.clone(),
            None,
            line(RGBA::hex(0x163521, 1.0), 0.9),
        ));
        strand.extend(shape(
            ID("garlandTwist"),
            wire,
            None,
            dashed(RGBA::hex(0x3F6B4A, 0.5), 0.3, &[0.5, 0.7]),
        ));
        strand.extend(shape(
            ID("garlandSockets"),
            shared(&sockets),
            solid(RGBA::hex(0x1D4A2A, 1.0)),
            line(RGBA::hex(0x0E2414, 0.8), 0.2),
        ));
        let mut g = GarlandDrawing {
            route_bounds,
            bulbs,
            looks: vec![],
            variant: -1,
            shadow,
            strand: Node::group(ID("garlandStrand"), strand).as_static(),
            parts: vec![],
            halos: SharedList::default(),
            glass: SharedList::default(),
        };
        g.parts = g.bulb_parts();
        g
    }

    /// Each bulb's shapes in its colors (none before the first draw).
    fn bulb_parts(&self) -> Vec<BulbParts> {
        let black = RGBA::hex(0x000000, 1.0);
        self.bulbs
            .iter()
            .enumerate()
            .map(|(i, bulb)| {
                let look = self.looks.get(i);
                let ix = i as u32;
                let glow: Vec<Node> = [
                    shape(
                        NodeId::indexed("bulbHaloOuter", ix),
                        bulb.outer.clone(),
                        look.and_then(|l| solid(l.halo_outer)),
                        None,
                    ),
                    shape(
                        NodeId::indexed("bulbHaloInner", ix),
                        bulb.inner.clone(),
                        look.and_then(|l| solid(l.halo_inner)),
                        None,
                    ),
                ]
                .into_iter()
                .flatten()
                .collect();
                BulbParts {
                    glow: Shared::new(glow),
                    body: shape(
                        NodeId::indexed("bulbBody", ix),
                        bulb.body.clone(),
                        look.and_then(|l| solid(l.body_fill)),
                        look.and_then(|l| line(l.body_stroke, 0.25)),
                    )
                    .map(Node::as_static),
                    dimmer: shape(
                        NodeId::indexed("bulbDimmer", ix),
                        bulb.body.clone(),
                        solid(black),
                        None,
                    )
                    .map(|n| Shared::new(vec![n])),
                    core: shape(
                        NodeId::indexed("bulbCore", ix),
                        bulb.core.clone(),
                        look.and_then(|l| solid(l.core)),
                        None,
                    )
                    .map(|n| Shared::new(vec![n])),
                }
            })
            .collect()
    }

    /// The wire's bounds.
    pub fn route_bounds(&self) -> Rect {
        self.route_bounds
    }

    pub fn bulb_count(&self) -> usize {
        self.bulbs.len()
    }

    fn recolor(&mut self, v: i64) {
        self.variant = v;
        let sets = &GarlandLights::SETS;
        let set = sets[std::cmp::min(std::cmp::max(v / 10, 0), sets.len() as i64 - 1) as usize];
        self.looks = (0..self.bulbs.len())
            .map(|i| {
                let c = set[i % set.len()];
                Look {
                    halo_outer: RGBA::hex(c.glow, 0.13),
                    halo_inner: RGBA::hex(c.glow, 0.2),
                    body_fill: RGBA::hex(c.body, 1.0),
                    body_stroke: RGBA::hex(c.glow, 0.55),
                    core: RGBA::hex(c.core, 0.9),
                }
            })
            .collect();
        self.parts = self.bulb_parts();
    }

    // MARK: - Geometry (from the approved draft)

    /// A mini bulb pointing along +y from its socket at the origin.
    pub fn drop() -> MutablePath {
        let mut p = MutablePath::new();
        p.move_to(Point::new(-0.95, 1.0));
        p.add_curve(
            Point::new(0.0, 4.7),
            Point::new(-1.3, 2.6),
            Point::new(-0.6, 4.2),
        );
        p.add_curve(
            Point::new(0.95, 1.0),
            Point::new(0.6, 4.2),
            Point::new(1.3, 2.6),
        );
        p.close_subpath();
        p
    }

    /// The wire's route: small swags along the back edge in the bezel, down the sides, and
    /// deeper swags along the front edge hanging onto the desk.
    pub fn route(b: Rect) -> Vec<Point> {
        let mut pts = vec![];
        let lerp =
            |a: Point, z: Point, t: f64| Point::new(a.x + (z.x - a.x) * t, a.y + (z.y - a.y) * t);
        let quad = |pts: &mut Vec<Point>, a: Point, k: Point, z: Point| {
            for i in 0..24 {
                let t = i as f64 / 24.0;
                let u = 1.0 - t;
                pts.push(Point::new(
                    u * u * a.x + 2.0 * u * t * k.x + t * t * z.x,
                    u * u * a.y + 2.0 * u * t * k.y + t * t * z.y,
                ));
            }
        };
        let swags = |pts: &mut Vec<Point>, a: Point, z: Point, n: i64, sag: Vector| {
            for k in 0..n {
                let p0 = lerp(a, z, k as f64 / n as f64);
                let p1 = lerp(a, z, (k + 1) as f64 / n as f64);
                let m = lerp(p0, p1, 0.5);
                quad(
                    pts,
                    p0,
                    Point::new(m.x + 2.0 * sag.dx, m.y + 2.0 * sag.dy),
                    p1,
                );
            }
        };
        let i = 1.9;
        let tl = Point::new(b.min_x() + i, b.min_y() + i);
        let tr = Point::new(b.max_x() - i, b.min_y() + i);
        let br = Point::new(b.max_x() - i, b.max_y() - 1.2);
        let bl = Point::new(b.min_x() + i, b.max_y() - 1.2);
        swags(&mut pts, tl, tr, 6, Vector::new(0.0, 1.3));
        swags(&mut pts, tr, br, 1, Vector::new(1.0, 0.0));
        swags(&mut pts, br, bl, 4, Vector::new(0.0, 5.5));
        swags(&mut pts, bl, tl, 1, Vector::new(-1.0, 0.0));
        pts.push(tl);
        pts
    }

    /// Bulbs every 7 units along the wire, pointing away from the keyboard, each tipped a
    /// little: where each sits and its angle.
    pub fn place(pts: &[Point], keyboard: Rect) -> Vec<(Point, f64)> {
        let spacing = 7.0;
        let center = Point::new(keyboard.mid_x(), keyboard.mid_y());
        let mut placed = vec![];
        let mut carry = spacing / 2.0;
        let mut tilt = Random::new(2030);
        for k in 1..pts.len() {
            let (a, z) = (pts[k - 1], pts[k]);
            let d = (z.x - a.x).hypot(z.y - a.y);
            // `guard d > 0` (NaN skips too).
            let positive = d > 0.0;
            if !positive {
                continue;
            }
            let mut s = carry;
            while s <= d {
                let t = s / d;
                let p = Point::new(a.x + (z.x - a.x) * t, a.y + (z.y - a.y) * t);
                let mut n = Vector::new(-(z.y - a.y) / d, (z.x - a.x) / d);
                if n.dx * (p.x - center.x) + n.dy * (p.y - center.y) < 0.0 {
                    n = Vector::new(-n.dx, -n.dy);
                }
                let tip = tilt.in_closed(-0.4..=0.4);
                placed.push((p, n.dy.atan2(n.dx) - PI / 2.0 + tip));
                s += spacing;
            }
            carry = s - d;
        }
        placed
    }
}

/// A `CAShapeLayer`: `None` when it has no path.
fn shape(
    id: NodeId,
    path: Option<Shared<Path>>,
    fill: Option<crate::display_list::Paint>,
    stroke: Option<crate::display_list::Stroke>,
) -> Option<Node> {
    Some(Node::shape(id, path?, fill, stroke))
}

/// `boundingBoxOfPath` of a polyline: its points' extent.
fn bounding_box(pts: &[Point]) -> Rect {
    let Some(first) = pts.first() else {
        return Rect::ZERO;
    };
    let (mut x0, mut y0, mut x1, mut y1) = (first.x, first.y, first.x, first.y);
    for p in pts {
        x0 = min(x0, p.x);
        y0 = min(y0, p.y);
        x1 = max(x1, p.x);
        y1 = max(y1, p.y);
    }
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

impl PropArt for GarlandDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        clock: f64,
    ) -> PropOutput {
        if pose.variant != self.variant {
            self.recolor(pose.variant);
        }
        let mode = pose.variant % 10;
        let count = self.bulbs.len() as i64;
        for (i, bulb) in self.bulbs.iter_mut().enumerate() {
            let b = GarlandLights::brightness(mode, i as i64, count, clock);
            // `guard abs(b − shown) > 0.02` (a NaN keeps what is shown).
            let moved = (b - bulb.shown).abs() > 0.02;
            if !moved {
                continue;
            }
            bulb.shown = b;
            bulb.glow_opacity = b as f32;
            bulb.core_opacity = b as f32;
            bulb.dimmer_opacity = ((1.0 - b) * 0.55) as f32;
        }
        // Every part keeps its path and color; only the light's opacities change, which the
        // rasterizer composites a static bitmap at.
        let (mut halos, mut glass) = (
            Vec::with_capacity(self.bulbs.len()),
            Vec::with_capacity(3 * self.bulbs.len()),
        );
        for (i, (bulb, parts)) in self.bulbs.iter().zip(&self.parts).enumerate() {
            let ix = i as u32;
            halos.push(
                Node::group(NodeId::indexed("bulbGlow", ix), parts.glow.clone())
                    .with_opacity(bulb.glow_opacity)
                    .as_static(),
            );
            glass.extend(parts.body.clone());
            glass.extend(parts.dimmer.as_ref().map(|n| {
                Node::group(NodeId::indexed("bulbDimmer", ix), n.clone())
                    .with_opacity(bulb.dimmer_opacity)
                    .as_static()
            }));
            glass.extend(parts.core.as_ref().map(|n| {
                Node::group(NodeId::indexed("bulbCore", ix), n.clone())
                    .with_opacity(bulb.core_opacity)
                    .as_static()
            }));
        }
        let mut group = vec![];
        group.extend(self.shadow.clone());
        group.push(Node::group(ID("garlandHalos"), self.halos.share(halos)));
        group.push(self.strand.clone());
        group.push(Node::group(ID("garlandGlass"), self.glass.share(glass)));
        let garland = Node::group(ID("garland"), group).with_opacity(presence(pose) as f32);
        PropOutput {
            nodes: vec![(PropAnchor::OnKeyboard, garland)],
            ..PropOutput::default()
        }
    }
}
