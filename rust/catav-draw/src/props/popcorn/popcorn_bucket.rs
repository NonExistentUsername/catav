//! `CatKit/Modules/Popcorn/PopcornBucket.swift`'s `PopcornBucketDrawing` (the prop and the
//! drawing's `stage` are `catav_core::modules::popcorn::popcorn_bucket`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId};
use crate::path::{Affine, MutablePath};
use crate::props::{gradient, line, mask_of, masked_gradient, shape, solid};
use crate::render::layer_kit::{LayerKit, transform};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::{PropPose, PropsLayer};
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Size, Vector};
use catav_core::layout::CatLayout;
use catav_core::modules::popcorn::popcorn_bucket::PopcornBucket;
use std::f64::consts::PI;

const ID: fn(&'static str) -> NodeId = NodeId::new;

/// A kernel: (x, y, radius, tone 0 white · 1 cream · 2 butter).
type Kernel = (f64, f64, f64, usize);

/// A striped popcorn bucket in the renderer's visual language: planes separated by value, soft
/// gradients, light from the upper left. Seen slightly from above, like the keyboard; its base
/// hides behind the keyboard's top edge. Canvas units (200 × 172, y down); colors are fixed
/// across themes.
pub struct PopcornBucketDrawing {
    /// The bucket's layers under the heap (the inside).
    inside: Vec<Node>,
    /// Per fill stage (full, half, nearly empty): the heap inside, and kernels spilling over
    /// the rim.
    heaps: Vec<Node>,
    spills: Vec<Node>,
    /// The wall and the rim, between the heap and the spill.
    wall: Vec<Node>,
    /// The kernel in the left paw, shown while the cat holds it.
    held: Node,
}

impl PopcornBucketDrawing {
    pub const CX: f64 = 43.5;
    pub const RIM_Y: f64 = 83.5;
    pub const RX: f64 = 13.0;
    pub const RY: f64 = 2.3;
    pub const BASE_Y: f64 = 114.0;
    pub const BASE_HALF: f64 = 9.2;
    /// Pop-in scales about this point (the base, at the keyboard's edge).
    pub const ANCHOR: Point = Point {
        x: Self::CX,
        y: 108.0,
    };
    /// The held kernel sits on top of the left paw.
    pub const HELD_OFFSET: Vector = Vector { dx: -0.5, dy: -4.0 };

    pub fn new(layout: &CatLayout) -> PopcornBucketDrawing {
        let c = Size::new(200.0, 172.0);
        let paw = layout.rest_paw_l;
        let held = Self::kernel(
            c,
            Point::new(paw.x + Self::HELD_OFFSET.dx, paw.y + Self::HELD_OFFSET.dy),
            2.4,
            1,
            7,
        );
        let mut inside = vec![];
        inside.extend(shape(
            ID("popcornInside"),
            &LayerKit::ellipse(
                Point::new(Self::CX, Self::RIM_Y),
                Self::RX - 0.6,
                Self::RY - 0.4,
            ),
            solid(RGBA::hex(0x3B1712, 1.0)),
            None,
        ));
        let heaps = (0..3)
            .map(|stage| {
                let kernels = Self::kernels(stage)
                    .iter()
                    .enumerate()
                    .map(|(i, k)| Self::kernel(c, Point::new(k.0, k.1), k.2, k.3, i as i64))
                    .collect::<Vec<_>>();
                Node::group(NodeId::indexed("popcornHeap", stage as u32), kernels)
            })
            .collect();
        let mut wall = vec![];
        wall.extend(Self::wall(c));
        wall.extend(Self::rim());
        let spills = (0..3)
            .map(|stage| {
                let kernels = Self::spill(stage)
                    .iter()
                    .enumerate()
                    .map(|(i, k)| Self::kernel(c, Point::new(k.0, k.1), k.2, k.3, 40 + i as i64))
                    .collect::<Vec<_>>();
                Node::group(NodeId::indexed("popcornSpill", stage as u32), kernels)
            })
            .collect();
        PopcornBucketDrawing {
            inside,
            heaps,
            spills,
            wall,
            held,
        }
    }

    // MARK: - Drawing (the art the user signed off)

    pub fn rim_point(angle: f64) -> Point {
        Point::new(
            Self::CX + Self::RX * angle.cos(),
            Self::RIM_Y + Self::RY * angle.sin(),
        )
    }

    /// The outer wall: the near half of the rim oval down to a narrower base.
    pub fn wall_path() -> MutablePath {
        let (cx, rim_y, rx, ry) = (Self::CX, Self::RIM_Y, Self::RX, Self::RY);
        let (base_y, base_half) = (Self::BASE_Y, Self::BASE_HALF);
        let mut p = MutablePath::new();
        let steps = 32;
        for k in 0..=steps {
            // 0 → π along the near (lower) side
            let a = k as f64 / steps as f64 * PI;
            let pt = Point::new(cx + rx * a.cos(), rim_y + ry * a.sin());
            if k == 0 {
                p.move_to(pt);
            } else {
                p.add_line(pt);
            }
        }
        p.add_line(Point::new(cx - base_half, base_y - 2.0));
        p.add_quad_curve(
            Point::new(cx - base_half + 2.0, base_y),
            Point::new(cx - base_half, base_y),
        );
        p.add_line(Point::new(cx + base_half - 2.0, base_y));
        p.add_quad_curve(
            Point::new(cx + base_half, base_y - 2.0),
            Point::new(cx + base_half, base_y),
        );
        p.close_subpath();
        p
    }

    /// x on the wall at height y, for a fraction f across (0 left … 1 right).
    pub fn x(f: f64, y: f64) -> f64 {
        let u = (y - Self::RIM_Y) / (Self::BASE_Y - Self::RIM_Y);
        let half = Self::RX + (Self::BASE_HALF - Self::RX) * u;
        Self::CX - half + 2.0 * half * f
    }

    /// Cream with red stripes, cylinder shading (lit from the upper left), the rim's soft shadow.
    fn wall(c: Size) -> Option<Node> {
        let (cx, rim_y, rx, ry) = (Self::CX, Self::RIM_Y, Self::RX, Self::RY);
        let base_y = Self::BASE_Y;
        let wall_path = Self::wall_path();
        let mut layers = vec![];
        layers.extend(shape(
            ID("popcornCream"),
            &wall_path,
            solid(RGBA::hex(0xF1E4CB, 1.0)),
            None,
        ));
        let mut sp = MutablePath::new();
        let n = 7;
        for k in (0..n).filter(|k| k % 2 == 0) {
            let (f0, f1) = (k as f64 / n as f64, (k + 1) as f64 / n as f64);
            sp.move_to(Point::new(Self::x(f0, rim_y - 3.0), rim_y - 3.0));
            sp.add_line(Point::new(Self::x(f1, rim_y - 3.0), rim_y - 3.0));
            sp.add_line(Point::new(Self::x(f1, base_y + 1.0), base_y + 1.0));
            sp.add_line(Point::new(Self::x(f0, base_y + 1.0), base_y + 1.0));
            sp.close_subpath();
        }
        layers.extend(shape(
            ID("popcornStripes"),
            &sp,
            solid(RGBA::hex(0xC4433A, 1.0)),
            None,
        ));
        layers.extend(gradient(
            ID("popcornShade"),
            c,
            Point::new((cx - rx) / c.width, 0.5),
            Point::new((cx + rx) / c.width, 0.5),
            &[
                RGBA::hex(0xFFFFFF, 0.20),
                RGBA::hex(0xFFFFFF, 0.0),
                RGBA::hex(0x000000, 0.0),
                RGBA::hex(0x2A0E0A, 0.38),
            ],
            Some(&[0.0, 0.3, 0.55, 1.0]),
        ));
        layers.extend(shape(
            ID("popcornUnderRim"),
            &LayerKit::ellipse(Point::new(cx, rim_y + 1.2), rx, ry + 0.4),
            solid(RGBA::hex(0x3A1410, 0.18)),
            None,
        ));
        let mask = mask_of(ID("popcornWall"), &wall_path)?;
        Some(Node::group(ID("popcornWall"), layers).with_mask(mask))
    }

    /// A light band around the opening, slightly shaded on the far right.
    fn rim() -> Vec<Node> {
        let mut out = vec![];
        out.extend(shape(
            ID("popcornRim"),
            &LayerKit::ellipse(Point::new(Self::CX, Self::RIM_Y), Self::RX, Self::RY),
            None,
            line(RGBA::hex(0xFBF4E6, 1.0), 1.3),
        ));
        let mut arc = MutablePath::new();
        for k in 0..=12 {
            let pt = Self::rim_point(-0.35 + k as f64 / 12.0 * 0.9);
            if k == 0 {
                arc.move_to(pt);
            } else {
                arc.add_line(pt);
            }
        }
        out.extend(shape(
            ID("popcornRimShade"),
            &arc,
            None,
            line(RGBA::hex(0x5A3A22, 0.25), 1.3),
        ));
        out
    }

    /// Back to front.
    pub fn kernels(stage: i64) -> &'static [Kernel] {
        match stage {
            // a dome: back row, middle, top, peak
            0 => &[
                (32.6, 82.4, 2.6, 1),
                (37.4, 81.4, 2.8, 0),
                (42.6, 80.9, 2.9, 2),
                (47.8, 81.3, 2.8, 1),
                (52.8, 82.4, 2.5, 0),
                (35.2, 78.9, 2.7, 0),
                (40.2, 77.6, 2.9, 1),
                (45.6, 77.7, 2.8, 0),
                (50.4, 79.0, 2.6, 2),
                (38.0, 75.4, 2.6, 2),
                (43.2, 74.4, 2.7, 0),
                (48.0, 75.6, 2.5, 1),
                (42.4, 72.0, 2.4, 1),
                (34.4, 83.6, 2.5, 0),
                (40.4, 83.0, 2.7, 1),
                (46.4, 83.2, 2.6, 0),
                (51.4, 83.8, 2.3, 1),
            ],
            1 => &[
                (34.6, 82.9, 2.6, 1),
                (39.6, 81.6, 2.8, 0),
                (45.2, 81.4, 2.7, 2),
                (50.6, 82.6, 2.5, 1),
                (42.6, 79.6, 2.6, 0),
                (37.6, 83.8, 2.5, 0),
                (47.8, 84.0, 2.5, 1),
            ],
            _ => &[
                (37.2, 84.4, 2.3, 1),
                (45.4, 84.9, 1.9, 0),
                (50.2, 84.2, 1.5, 2),
            ],
        }
    }

    pub fn spill(stage: i64) -> &'static [Kernel] {
        match stage {
            0 => &[(36.8, 85.8, 2.3, 0), (49.2, 86.0, 2.2, 2)],
            1 => &[(44.2, 86.1, 2.1, 1)],
            _ => &[],
        }
    }

    /// A popped kernel: irregular lobes, lit from the top left, a little shading underneath.
    pub fn kernel(c: Size, center: Point, r: f64, tone: usize, seed: i64) -> Node {
        let s = seed as f64;
        let lobes = [
            (0.0, 0.0, r * 0.82),
            (
                (s * 1.3).cos() * r * 0.5,
                (s * 1.3).sin() * r * 0.42 - r * 0.12,
                r * 0.64,
            ),
            (
                (s * 1.3 + 2.1).cos() * r * 0.55,
                (s * 1.3 + 2.1).sin() * r * 0.4 - r * 0.08,
                r * 0.6,
            ),
            (
                (s * 1.3 + 4.2).cos() * r * 0.48,
                (s * 1.3 + 4.2).sin() * r * 0.36,
                r * 0.54,
            ),
        ];
        let mut path = MutablePath::new();
        for (dx, dy, rr) in lobes {
            path.add_path(
                &LayerKit::ellipse(Point::new(center.x + dx, center.y + dy), rr, rr * 0.9),
                &Affine::IDENTITY,
            );
        }
        let fill = [0xFFF8EC, 0xF5E9CF, 0xF2D48A][tone];
        let id = NodeId::indexed("popcornKernel", seed as u32);
        let mut g = vec![];
        g.extend(shape(id, &path, solid(RGBA::hex(fill, 1.0)), None));
        g.extend(masked_gradient(
            NodeId::indexed("popcornKernelLight", seed as u32),
            c,
            Point::new((center.x - r) / c.width, (center.y - r) / c.height),
            Point::new((center.x + r * 0.8) / c.width, (center.y + r) / c.height),
            &[
                RGBA::hex(0xFFFFFF, 0.6),
                RGBA::hex(0xFFFFFF, 0.0),
                RGBA::hex(0x7A5424, 0.32),
            ],
            Some(&[0.0, 0.42, 1.0]),
            &path,
        ));
        Node::group(id, g)
    }
}

impl PropArt for PopcornBucketDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let stage = PopcornBucket::stage(pose.fill) as usize;
        // Leaves behind the keyboard.
        let sink = pose.drop + PropsLayer::SLIDE_DISTANCE * pose.leaving * pose.leaving;
        let t = LayerKit::scale(pose.shown, pose.shown, Self::ANCHOR)
            .concatenating(&LayerKit::translation(0.0, sink));
        let mut layers = self.inside.clone();
        layers.push(self.heaps[stage].clone());
        layers.extend(self.wall.iter().cloned());
        layers.push(self.spills[stage].clone());
        let bucket = Node::group(ID("popcornBucket"), layers).with_transform(transform(&t));
        let held = if pose.holding {
            Node::group(ID("popcornHeld"), vec![self.held.clone()])
        } else {
            Node::group(ID("popcornHeld"), vec![])
        };
        PropOutput {
            nodes: vec![(PropAnchor::Scene, bucket), (PropAnchor::LeftPaw, held)],
            ..PropOutput::default()
        }
    }
}
