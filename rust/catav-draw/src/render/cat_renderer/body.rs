//! The cat's body: its transform, tail and the part of the list behind the keyboard.

use super::{CatRenderer, ID, LookParts, black, line, shape_of, solid};
use crate::display_list::{Mask, Node, Shared};
use crate::path::MutablePath;
use crate::render::layer_kit::{LayerKit, transform};
use crate::scene::PropAnchor;
use catav_core::geom::{Point, clamp};
use catav_core::math::min;
use tiny_skia::Path;

impl CatRenderer {
    /// `CatRenderer.bodyPath`.
    pub fn body_path() -> Path {
        let mut p = MutablePath::new();
        p.move_to(Point::new(62.0, 142.0));
        p.add_curve(
            Point::new(100.0, 82.0),
            Point::new(58.0, 104.0),
            Point::new(72.0, 82.0),
        );
        p.add_curve(
            Point::new(138.0, 142.0),
            Point::new(128.0, 82.0),
            Point::new(142.0, 104.0),
        );
        p.close_subpath();
        p.path().expect("the body")
    }

    /// The body: breathing and curl about its base, lean, lift.
    fn body_transform(&self) -> crate::path::Affine {
        let pose = &self.pose;
        let base = self.layout.body_base;
        let mut bt = LayerKit::scale(
            1.0 + 0.012 * pose.breath + pose.body_squash * 0.06,
            1.0 + 0.022 * pose.breath - pose.body_squash * 0.18,
            base,
        );
        bt = bt.concatenating(&LayerKit::rotation(
            self.layout.lean_angle(pose.body_lean),
            base,
        ));
        bt.concatenating(&LayerKit::translation(
            pose.body_lean * 0.25,
            pose.body_lift,
        ))
    }

    /// The tail: tapered, and never dropping out of sight behind the keyboard.
    fn tail_path(&self) -> Option<Path> {
        let pose = &self.pose;
        let tuck = clamp(pose.tail_tuck, 0.0, 1.0);
        let root = Point::lerp(self.layout.tail_base, Point::new(128.0, 104.0), tuck);
        let start = self.layout.leaned(root, pose.body_lean)
            + Point::new(0.0, pose.body_lift + pose.body_squash * 6.0);
        let mut pts = vec![start];
        let mut p = start;
        for (i, a) in pose.tail_angles.iter().enumerate() {
            p = p + Point::new(a.cos(), a.sin()) * self.layout.tail_segment_length;
            if i >= 2 {
                p.y = min(p.y, 107.5);
            }
            pts.push(p);
        }
        LayerKit::tapered_stroke(&pts, 8.0, 4.6).path()
    }

    /// The rim light, the tail and the body: behind the keyboard, cut at its top edge while the
    /// cat ducks (the tail can still peek over it).
    pub(super) fn lower(&self, look: &LookParts) -> Node {
        let p = &self.palette;
        let kept = &self.kept;
        let bt = transform(&self.body_transform());
        let ht = transform(&self.head_transform());
        let (ear_lt, ear_rt) = self.ear_transforms();
        let tail = self.tail_path().map(Shared::new);
        let rim_width = self.rim_width();
        let mut mask = Vec::with_capacity(3);
        mask.extend(shape_of(
            ID("rimTail"),
            tail.clone(),
            None,
            line(black(), rim_width),
        ));
        mask.push(Node::group(ID("rimBody"), look.rim_body.clone()).with_transform(bt));
        let mut rim_head = Vec::with_capacity(3);
        for (id, part, t) in [
            ("rimEarL", &look.rim_ears[0], ear_lt),
            ("rimEarR", &look.rim_ears[1], ear_rt),
        ] {
            if let Some(part) = part {
                rim_head.push(Node::group(ID(id), part.clone()).with_transform(transform(&t)));
            }
        }
        rim_head.push(look.rim_head.clone());
        mask.push(
            Node::group(ID("rimHeadGroup"), kept.rim_head.share(rim_head)).with_transform(ht),
        );
        let mut children = Vec::with_capacity(3);
        if let Some(fill) = &look.rim_fill {
            children.push(
                Node::group(ID("rimGradient"), fill.clone())
                    .with_mask(Mask::Shapes(kept.rim_mask.share(mask))),
            );
        }
        let tail_fill = if p.has_patches {
            p.patch_a
        } else {
            p.fur_shade
        };
        children.extend(shape_of(ID("tailFill"), tail, solid(tail_fill), None));
        children.push(self.body_group(look).with_transform(bt));
        let lower = Node::group(ID("lower"), kept.lower.share(children));
        match self.cut {
            Some(cut) => lower.with_mask(self.cut_mask(ID("lowerCut"), cut)),
            None => lower,
        }
    }

    /// The body (behind the keyboard), with what is worn at the neck.
    fn body_group(&self, look: &LookParts) -> Node {
        let mut out = Vec::with_capacity(look.body.len() + 2);
        out.extend(look.body.iter().cloned());
        if !self.neck_hidden {
            out.push(look.accessories_neck.clone());
        }
        out.push(self.props_group("propsNeck", PropAnchor::Neck));
        Node::group(ID("bodyGroup"), self.kept.body.share(out))
    }
}
