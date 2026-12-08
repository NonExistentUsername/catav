//! The cat's eyes: iris, pupil, lids and the night glow.

use super::{CatRenderer, black, line, shape, shape_of, solid};
use crate::color::RGBA;
use crate::display_list::{Mask, Node, NodeId, Nodes, Shadow, Shared};
use crate::path::MutablePath;
use crate::render::layer_kit::{LayerKit, transform};
use crate::theme::CatPalette;
use catav_core::geom::{Point, Vector, clamp, lerp};
use catav_core::math::{max, min};

/// An eye's glow, iris and the mask of its content.
pub(super) type EyeStill = (Option<Node>, Option<Node>, Option<Mask>);

/// An eye's lower lid (when shown), upper lid and lid edge.
pub(super) type EyeLids = (Option<Node>, Option<Node>, Option<Node>);

/// What the lids are drawn from: the fur and lid edge colors, how open the eye is (up to 1), the
/// smile and the lids' tilt.
pub(super) type LidsKey = (RGBA, RGBA, f64, f64, f64);

/// What the eyes are drawn from.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct EyeKey {
    palette: CatPalette,
    eye_open: f64,
    eye_smile: f64,
    pupil: f64,
    gaze: Vector,
    lid_tilt: f64,
    glow: f32,
}

impl CatRenderer {
    /// The eyes, as last drawn while the pose's eyes, the palette and the night stay the same.
    pub(super) fn eyes(&self) -> Nodes {
        let pose = &self.pose;
        let key = EyeKey {
            palette: self.palette,
            eye_open: pose.eye_open,
            eye_smile: pose.eye_smile,
            pupil: pose.pupil,
            gaze: pose.gaze,
            lid_tilt: pose.lid_tilt,
            glow: self.eye_glow_opacity(),
        };
        self.kept.eyes.get(key, || Shared::new(self.draw_eyes()))
    }

    /// The eyes: an iris and a slit pupil, an upper lid that can tilt, a lower lid for content
    /// squints, and a glow around each at night (behind the eye, unmasked).
    fn draw_eyes(&self) -> Vec<Node> {
        let p = &self.palette;
        let pose = &self.pose;
        let open = clamp(pose.eye_open, 0.0, 1.3);
        let wide = 1.0 + max(0.0, open - 1.0) * 0.45;
        let smile = clamp(pose.eye_smile, 0.0, 1.0);
        let visible_open = min(open, 1.0);
        let content = Self::content(open, smile);
        let mut out = vec![];
        for (i, (center, side)) in [(self.layout.eye_l, -1.0), (self.layout.eye_r, 1.0)]
            .into_iter()
            .enumerate()
        {
            if open < 0.1 {
                continue;
            }
            let n = |name| eye_id(name, i);
            let glow_opacity = self.eye_glow_opacity();
            let (glow, iris, mask) = self.kept.eye_still[i]
                .get((p.iris, glow_opacity), || self.eye_still(i, glow_opacity));
            let mut group = Vec::with_capacity(2);
            group.extend(glow);
            let lids_key = (p.fur, p.lid_edge, visible_open, smile, pose.lid_tilt);
            let lids = self.kept.eye_lids[i].get(lids_key, || {
                self.eye_lids(i, center, side, visible_open, smile)
            });
            group.push(self.eye_content(i, center, visible_open, iris, lids, mask));
            out.push(
                Node::group(n("eye"), group)
                    .with_transform(transform(&LayerKit::scale(wide, wide, center)))
                    .with_opacity((1.0 - content) as f32),
            );
        }
        out
    }

    /// Eye `i`'s glow, iris and the mask of its content.
    fn eye_still(&self, i: usize, glow_opacity: f32) -> EyeStill {
        let p = &self.palette;
        let s = &self.statics;
        let n = |name| eye_id(name, i);
        let mut glow_fill = p.iris;
        glow_fill.a = 0.35;
        let glow = s.glow[i].as_ref().map(|glow| {
            Node::shape(n("eyeGlow"), glow.clone(), solid(glow_fill), None)
                .with_shadow(Shadow {
                    color: p.iris,
                    opacity: 0.95,
                    radius: 3.2,
                    offset: Vector::ZERO,
                    path: None,
                })
                .with_opacity(glow_opacity)
        });
        let iris = shape(n("iris"), &s.iris[i], solid(p.iris), None);
        let mask = s.iris[i].as_ref().map(|mask| {
            Mask::Shapes(
                vec![Node::shape(
                    n("eyeMask"),
                    mask.clone(),
                    solid(black()),
                    None,
                )]
                .into(),
            )
        });
        (glow, iris, mask)
    }

    /// Eye `i`'s lower lid (when shown), upper lid and lid edge.
    fn eye_lids(
        &self,
        i: usize,
        center: Point,
        side: f64,
        visible_open: f64,
        smile: f64,
    ) -> EyeLids {
        let p = &self.palette;
        let pose = &self.pose;
        let n = |name| eye_id(name, i);
        let top = center.y - Self::IRIS_RY;
        let h = Self::IRIS_RY * 2.0;
        let lid_y = top + (1.0 - visible_open) * h;
        let mut lid = MutablePath::new();
        lid.move_to(Point::new(center.x - 8.0, top - 4.0));
        lid.add_line(Point::new(center.x + 8.0, top - 4.0));
        lid.add_line(Point::new(center.x + 8.0, lid_y - 0.6));
        lid.add_quad_curve(
            Point::new(center.x - 8.0, lid_y - 0.6),
            Point::new(center.x, lid_y + 1.8),
        );
        lid.close_subpath();
        let mut edge = MutablePath::new();
        edge.move_to(Point::new(center.x + 8.0, lid_y - 0.6));
        edge.add_quad_curve(
            Point::new(center.x - 8.0, lid_y - 0.6),
            Point::new(center.x, lid_y + 1.8),
        );
        // Positive tilt drops the outer corners (sleepy); negative lifts them (focused).
        let tilt = transform(&LayerKit::rotation(side * pose.lid_tilt, center));

        // The lower lid is hidden unless the cat smiles (0.02 and up).
        let lower_lid = if smile < 0.02 {
            None
        } else {
            let bottom = center.y + Self::IRIS_RY;
            let low_y = bottom - smile * 0.5 * h;
            let mut low = MutablePath::new();
            low.move_to(Point::new(center.x - 8.0, bottom + 4.0));
            low.add_line(Point::new(center.x + 8.0, bottom + 4.0));
            low.add_line(Point::new(center.x + 8.0, low_y + 1.5 * smile));
            low.add_quad_curve(
                Point::new(center.x - 8.0, low_y + 1.5 * smile),
                Point::new(center.x, low_y - 3.4 * smile),
            );
            low.close_subpath();
            shape_of(n("lowerLid"), low.path(), solid(p.fur), None)
        };
        let lid =
            shape_of(n("lid"), lid.path(), solid(p.fur), None).map(|l| l.with_transform(tilt));
        let lid_edge = shape_of(n("lidEdge"), edge.path(), None, line(p.lid_edge, 0.9)).map(|e| {
            e.with_transform(tilt)
                .with_opacity(if visible_open > 0.95 { 0.45 } else { 1.0 })
        });
        (lower_lid, lid, lid_edge)
    }

    /// Eye `i`'s content, clipped to its iris: the iris, the pupil following the gaze, two
    /// glints, then the lids.
    fn eye_content(
        &self,
        i: usize,
        center: Point,
        visible_open: f64,
        iris: Option<Node>,
        lids: EyeLids,
        mask: Option<Mask>,
    ) -> Node {
        let p = &self.palette;
        let pose = &self.pose;
        let n = |name| eye_id(name, i);
        let (lower_lid, lid, lid_edge) = lids;
        let pc = center + Point::new(pose.gaze.dx * 1.9, pose.gaze.dy * 1.3);
        let pupil = LayerKit::ellipse(
            pc,
            lerp(1.2, 4.9, pose.pupil) * lerp(0.5, 1.0, visible_open),
            5.4,
        );
        let g = Point::new(pose.gaze.dx * 0.4, pose.gaze.dy * 0.3);
        let glint = LayerKit::ellipse(center + Point::new(2.2, -2.8) + g, 1.3, 1.3);
        let glint2 = LayerKit::ellipse(center + Point::new(-1.6, 2.4) + g, 0.55, 0.55);
        let mut parts = Vec::with_capacity(7);
        parts.extend(iris);
        parts.extend(shape_of(n("pupil"), pupil.path(), solid(p.pupil), None));
        parts.extend(shape_of(n("glint"), glint.path(), solid(p.glint), None));
        parts.extend(
            shape_of(n("glint2"), glint2.path(), solid(p.glint), None).map(|g| g.with_opacity(0.6)),
        );
        parts.extend(lower_lid);
        parts.extend(lid);
        parts.extend(lid_edge);
        let mut content_group = Node::group(n("eyeContent"), parts);
        if let Some(mask) = mask {
            content_group = content_group.with_mask(mask);
        }
        content_group
    }
}

/// The node id of eye `i`'s `name`.
fn eye_id(name: &'static str, i: usize) -> NodeId {
    NodeId::indexed(name, i as u32)
}
