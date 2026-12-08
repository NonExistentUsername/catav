//! The forelegs: each a gradient limb with a paw and toe notches.

use super::{CatRenderer, ID, black, line, shape_of, solid};
use crate::color::RGBA;
use crate::display_list::{Mask, Node, NodeId, Paint, Shared, Stroke};
use crate::path::{MutablePath, union_outline};
use crate::render::layer_kit::LayerKit;
use catav_core::behavior::paw_planner::Paw;
use catav_core::geom::{Point, Rect, clamp};
use catav_core::math::{max, min};

impl CatRenderer {
    /// The foreleg recedes into depth: drawn from shoulder to paw with a gentle outward bow, never
    /// folded at a visible elbow.
    pub fn bow_control(s: Point, paw: Point, side: Paw) -> Point {
        let d = paw - s;
        let l = d.length();
        let mut n = Point::new(-d.y, d.x).normalized();
        if (side == Paw::Left && n.x > 0.0) || (side == Paw::Right && n.x < 0.0) {
            n = n * -1.0;
        }
        let bow = clamp(0.1 * l, 1.0, 3.5);
        Point::lerp(s, paw, 0.5) + n * bow
    }

    /// Forelegs: each a gradient (shoulder shade → fur) masked by leg + paw, plus a dark edge
    /// only along the lower side. In sublayer order under `render(in:)`; on screen ordered by
    /// depth so a nearer paw draws on top.
    pub(super) fn arms_group(&self) -> Node {
        let mut arms: Vec<(f64, Node)> = Paw::ALL.iter().map(|&paw| self.arm(paw)).collect();
        if self.options.on_screen {
            arms.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        Node::group(
            ID("armsGroup"),
            arms.into_iter().map(|(_, n)| n).collect::<Vec<_>>(),
        )
    }

    /// One foreleg's container and its `zPosition`.
    fn arm(&self, paw: Paw) -> (f64, Node) {
        let p = &self.palette;
        let layout = &self.layout;
        let i = if paw == Paw::Left { 0 } else { 1 };
        let n = |name| NodeId::indexed(name, i);
        let pp = self.pose.paw(paw);
        let d = layout.depth(pp.target.y);
        let scale = self.pose.paw_scale;
        let squash = clamp(pp.press, 0.0, 1.0);
        let raised = pp.target.y < pp.shoulder.y - 4.0;
        let end_width = layout.paw_end_width * d * min(scale, 1.15);
        let control = Self::bow_control(pp.shoulder, pp.target, paw);
        let limb = LayerKit::tapered_limb(
            pp.shoulder,
            control,
            pp.target,
            layout.upper_arm_width,
            end_width,
            12,
        )
        .path();
        let mut u = (pp.target - pp.shoulder).normalized();
        if u == Point::ZERO {
            u = Point::new(0.0, 1.0);
        }
        let v = Point::new(-u.y, u.x);
        let canvas = Rect::new(0.0, 0.0, layout.canvas.width, layout.canvas.height);
        let (ry, paw_mask, colors, edge, edge_mask, toe_color);
        if raised {
            // A "mitten": rounded paw with three toe bumps, pointing away from the shoulder, flat
            // fur with a light outline so it reads against the face.
            let rx = 7.0 * scale;
            ry = 6.0 * scale;
            let mitten = LayerKit::mitten(pp.target, u, rx, ry);
            paw_mask = mitten.as_ref().map(|m| m.path().clone());
            colors = [p.fur, p.fur];
            let united = match (&limb, &mitten) {
                (Some(l), Some(m)) => union_outline(l, m.path()),
                _ => None,
            };
            edge = united.map(|u| u.node(n("armEdge"), None, line(p.raised_edge, 1.0)));
            edge_mask = Rect::new(0.0, 0.0, layout.canvas.width, max(pp.shoulder.y - 3.0, 0.0));
            toe_color = p.raised_edge;
        } else {
            let rx = 6.4 * d * scale * (1.0 + 0.1 * squash);
            ry = 4.8 * d * scale * (1.0 - 0.16 * squash);
            paw_mask = LayerKit::ellipse(pp.target, rx, ry).path();
            colors = [p.fur_shade, p.fur];
            let path = LayerKit::limb_edge(
                pp.shoulder,
                control,
                pp.target,
                layout.upper_arm_width,
                end_width,
                rx,
                ry,
            )
            .path();
            edge = shape_of(n("armEdge"), path, None, line(p.arm_edge, 1.1));
            edge_mask = canvas;
            toe_color = p.toe;
        }
        // After a theme change, until the next frame: `applyPalette`'s resting colors.
        let (colors, edge, toe_color) = if self.arms_repainted {
            let recolor = |node: Node| recolor_strokes(node, p.arm_edge);
            ([p.fur_shade, p.fur], edge.map(recolor), p.toe)
        } else {
            (colors, edge, toe_color)
        };
        let blend = Point::lerp(pp.shoulder, pp.target, 0.3);
        let (w, h) = (layout.canvas.width, layout.canvas.height);
        let gradient = Paint::linear(
            Point::new(pp.shoulder.x / w, pp.shoulder.y / h),
            Point::new(blend.x / w, blend.y / h),
            &colors,
            None,
            canvas,
        );
        let mut container = Vec::with_capacity(3);
        let mut mask = Vec::with_capacity(2);
        mask.extend(shape_of(n("limbMask"), limb, solid(black()), None));
        mask.extend(shape_of(n("pawMask"), paw_mask, solid(black()), None));
        if let Some(fill) = self.statics.canvas.clone() {
            container.push(
                Node::shape(n("armFill"), fill, Some(gradient), None)
                    .with_mask(Mask::Shapes(mask.into())),
            );
        }
        let edge_mask = if edge_mask == canvas {
            self.statics.canvas.clone()
        } else {
            crate::path::rect(edge_mask).map(Shared::new)
        };
        if let (Some(edge), Some(m)) = (edge, edge_mask) {
            container.push(edge.with_mask(Mask::Shapes(
                vec![Node::shape(n("armEdgeMask"), m, solid(black()), None)].into(),
            )));
        }
        // Toe notches run along the leg: down on the keyboard, up when raised.
        let mut toes = MutablePath::new();
        for side in [-1.8, 1.8] {
            toes.move_to(pp.target + u * (0.35 * ry) + v * (side * d * scale));
            toes.add_line(pp.target + u * (0.9 * ry) + v * (side * d * scale));
        }
        container.extend(shape_of(n("toes"), toes.path(), None, line(toe_color, 0.8)));
        (pp.target.y, Node::group(n("arm"), container))
    }
}

/// `node` with every stroke in `color`.
fn recolor_strokes(node: Node, color: RGBA) -> Node {
    match node {
        Node::Group {
            id,
            transform,
            opacity,
            mask,
            shadow,
            children,
            is_static,
            animation,
        } => Node::Group {
            id,
            transform,
            opacity,
            mask,
            shadow,
            children: children
                .iter()
                .map(|c| recolor_strokes(c.clone(), color))
                .collect(),
            is_static,
            animation,
        },
        Node::Shape {
            id,
            path,
            fill,
            stroke,
        } => Node::Shape {
            id,
            path,
            fill,
            stroke: stroke.map(|s| Stroke { color, ..s }),
        },
        text => text,
    }
}
