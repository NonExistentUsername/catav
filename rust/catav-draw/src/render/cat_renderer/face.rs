//! The cat's head: ears, fur, features, whiskers, the mouth, and the look parts built once per palette and theme.

use super::{CatRenderer, ID, LookParts, black, line, shape, shape_of, solid};
use crate::color::RGBA;
use crate::display_list::{Mask, Node, NodeId, Nodes, Paint, Shared};
use crate::path::{MutablePath, Union, union_outline};
use crate::render::layer_kit::{LayerKit, transform};
use crate::scene::PropAnchor;
use catav_core::geom::{Point, Rect, clamp};
use catav_core::math::{max, min};
use std::sync::OnceLock;
use tiny_skia::Path;

impl CatRenderer {
    /// `CatRenderer.headPath`: the head ellipse ∪ two mirrored cheek tufts.
    pub fn head_path() -> &'static Union {
        static HEAD: OnceLock<Union> = OnceLock::new();
        HEAD.get_or_init(|| {
            let head = LayerKit::ellipse(Point::new(100.0, 62.0), 32.0, 27.0);
            let mut tufts = MutablePath::new();
            for s in [-1.0, 1.0] {
                tufts.move_to(Point::new(100.0 + s * 29.5, 66.0));
                tufts.add_line(Point::new(100.0 + s * 35.0, 72.5));
                tufts.add_line(Point::new(100.0 + s * 30.6, 73.2));
                tufts.add_line(Point::new(100.0 + s * 32.6, 77.6));
                tufts.add_line(Point::new(100.0 + s * 26.0, 79.0));
                tufts.close_subpath();
            }
            union_outline(
                &head.path().expect("the head"),
                &tufts.path().expect("the tufts"),
            )
            .expect("the head has area")
        })
    }

    pub(super) fn ear_path(left: bool, inner: bool) -> Option<Path> {
        let s = if left { 1.0 } else { -1.0 };
        let x = |v: f64| 100.0 - s * (100.0 - v);
        let mut p = MutablePath::new();
        // Bases run deep under the head so a rotated (flattened) ear never shows a flat cut.
        if inner {
            p.move_to(Point::new(x(75.0), 46.0));
            p.add_line(Point::new(x(73.3), 28.5));
            p.add_quad_curve(Point::new(x(75.8), 27.3), Point::new(x(73.3), 25.8));
            p.add_line(Point::new(x(89.5), 39.5));
            p.add_line(Point::new(x(90.0), 46.0));
        } else {
            p.move_to(Point::new(x(71.5), 55.0));
            p.add_line(Point::new(x(69.6), 26.0));
            p.add_quad_curve(Point::new(x(73.5), 22.5), Point::new(x(69.6), 20.3));
            p.add_line(Point::new(x(95.0), 38.0));
            p.add_line(Point::new(x(95.5), 50.0));
        }
        p.close_subpath();
        p.path()
    }

    pub(super) fn whisker_path(s: f64) -> Option<Path> {
        let mut p = MutablePath::new();
        let x = |v: f64| 100.0 + s * (100.0 - v);
        for (root, tip) in [
            (Point::new(x(86.0), 72.5), Point::new(x(61.0), 70.0)),
            (Point::new(x(86.0), 75.5), Point::new(x(62.0), 79.5)),
        ] {
            p.move_to(root);
            p.add_quad_curve(
                tip,
                Point::new((root.x + tip.x) / 2.0, (root.y + tip.y) / 2.0 + 3.0),
            );
        }
        p.path()
    }

    /// A soft top-light / bottom-shade overlay in `frame`, clipped to `path`.
    fn volume_layer(&self, id: NodeId, path: &Path, frame: Rect) -> Option<Node> {
        let p = &self.palette;
        let clear = RGBA::gray(0.0, 0.0);
        let paint = Paint::linear(
            Point::new(0.5, 0.0),
            Point::new(0.5, 1.0),
            &[p.volume_light, clear, clear, p.volume_shade],
            Some(&[0.0, 0.55, 0.65, 1.0]),
            frame,
        );
        let fill = crate::path::rect(frame)?;
        let mask = Node::shape(id, path.clone(), solid(black()), None);
        Some(Node::shape(id, fill, Some(paint), None).with_mask(Mask::Shapes(vec![mask].into())))
    }

    pub(super) fn head_transform(&self) -> crate::path::Affine {
        let pose = &self.pose;
        let ht = LayerKit::rotation(pose.head_tilt, self.layout.head_pivot);
        ht.concatenating(&LayerKit::translation(
            pose.head_offset.dx,
            pose.head_offset.dy,
        ))
    }

    /// The ears rotate within a natural range; flattened ears drop and spread ("airplane ears").
    pub(super) fn ear_transforms(&self) -> (crate::path::Affine, crate::path::Affine) {
        let pose = &self.pose;
        let (e_l, e_r) = (clamp(pose.ear_l, -0.35, 0.6), clamp(pose.ear_r, -0.35, 0.6));
        let left = LayerKit::rotation(-e_l, self.layout.ear_pivot_l).concatenating(
            &LayerKit::translation(-1.2 * max(e_l, 0.0), 2.0 * max(e_l, 0.0)),
        );
        let right = LayerKit::rotation(e_r, self.layout.ear_pivot_r).concatenating(
            &LayerKit::translation(1.2 * max(e_r, 0.0), 2.0 * max(e_r, 0.0)),
        );
        (left, right)
    }

    /// What only the look decides: the rim light's gradient and the strokes that mask it, the
    /// body's and the head's fur, patches, volume and features, the accessories.
    pub(super) fn look_parts(&self) -> LookParts {
        let p = &self.palette;
        let s = &self.statics;
        let rim_width = self.rim_width();
        let rim = |id: &'static str, path: &Option<Path>| {
            shape(ID(id), path, None, line(black(), rim_width))
        };
        let wrapped = |n: Option<Node>| n.map(|n| Shared::new(vec![n]));
        LookParts {
            rim_fill: self.rim_fill(),
            rim_body: Shared::new(vec![Node::shape(
                ID("rimBody"),
                s.body.clone(),
                None,
                line(black(), rim_width),
            )]),
            rim_ears: [
                wrapped(rim("rimEarL", &s.ear_l)),
                wrapped(rim("rimEarR", &s.ear_r)),
            ],
            rim_head: s.head.node(ID("rimHead"), None, line(black(), rim_width)),
            body: self.body_nodes(),
            accessories_neck: Node::group(ID("accessoriesNeck"), self.accessories.neck.clone()),
            ears: self.ear_nodes(),
            head: self.head_nodes(),
            closed_eyes: shape(
                ID("closedEyes"),
                &s.closed_eyes,
                None,
                line(p.lid_line, 1.4),
            ),
            happy_eyes: wrapped(shape(
                ID("happyEyes"),
                &s.happy_eyes,
                None,
                line(p.lid_line, 1.5),
            )),
            nose: shape(ID("nose"), &s.nose, solid(p.nose), None),
            mouth_closed: shape(ID("mouthClosed"), &s.mouth_closed, None, line(p.mouth, 1.1)),
            whiskers: [
                wrapped(shape(
                    ID("whiskersL"),
                    &s.whiskers_l,
                    None,
                    line(p.whisker, 0.9),
                )),
                wrapped(shape(
                    ID("whiskersR"),
                    &s.whiskers_r,
                    None,
                    line(p.whisker, 0.9),
                )),
            ],
            accessories_head: Node::group(ID("accessoriesHead"), self.accessories.head.clone()),
        }
    }

    /// The width of the rim light's strokes.
    pub(super) fn rim_width(&self) -> f64 {
        if self.theme.increase_contrast {
            4.0
        } else {
            2.6
        }
    }

    /// Rim light: one gradient masked by strokes of every silhouette part. The fills are drawn
    /// on top, so only the outer half of each stroke, the true outer silhouette, stays visible.
    fn rim_fill(&self) -> Option<Nodes> {
        let p = &self.palette;
        let canvas = Rect::new(
            0.0,
            0.0,
            self.layout.canvas.width,
            self.layout.canvas.height,
        );
        crate::path::rect(canvas).map(|fill| {
            let paint = Paint::linear(
                Point::new(0.15, 0.0),
                Point::new(0.85, 1.0),
                &[p.rim_top, p.rim_bottom],
                None,
                canvas,
            );
            // The gradient lies still on the canvas while its mask follows the cat: static.
            Shared::new(vec![
                Node::shape(ID("rimFill"), fill, Some(paint), None).as_static(),
            ])
        })
    }

    /// The body's fur, patches, chest and volume, back to front.
    fn body_nodes(&self) -> Vec<Node> {
        let p = &self.palette;
        let s = &self.statics;
        let mut body = vec![Node::shape(
            ID("bodyShape"),
            s.body.clone(),
            solid(p.fur_shade),
            None,
        )];
        if p.has_patches
            && let Some(n) = shape(ID("bodyPatches"), &s.body_patches, solid(p.patch_a), None)
        {
            let mask = Node::shape(ID("bodyMask"), s.body.clone(), solid(black()), None);
            body.push(n.with_mask(Mask::Shapes(vec![mask].into())));
        }
        if p.has_muzzle {
            body.extend(shape(ID("chest"), &s.chest, solid(p.muzzle), None));
        }
        body.extend(self.volume_layer(
            ID("bodyVolume"),
            &s.body,
            Rect::new(56.0, 80.0, 88.0, 64.0),
        ));
        body
    }

    /// Each ear's outer and inner shapes.
    fn ear_nodes(&self) -> [Vec<Node>; 2] {
        let p = &self.palette;
        let s = &self.statics;
        let ear = |outer: &'static str,
                   inner: &'static str,
                   paths: (&Option<Path>, &Option<Path>),
                   fill| {
            let mut ear = vec![];
            ear.extend(shape(ID(outer), paths.0, solid(fill), None));
            ear.extend(shape(ID(inner), paths.1, solid(p.ear_inner), None));
            ear
        };
        [
            ear(
                "earLShape",
                "earLInner",
                (&s.ear_l, &s.ear_l_inner),
                if p.has_patches { p.patch_a } else { p.fur },
            ),
            ear(
                "earRShape",
                "earRInner",
                (&s.ear_r, &s.ear_r_inner),
                if p.has_patches { p.patch_b } else { p.fur },
            ),
        ]
    }

    /// The head's fur, patches, volume, stripes and muzzle, back to front.
    fn head_nodes(&self) -> Vec<Node> {
        let p = &self.palette;
        let s = &self.statics;
        let mut head = vec![
            s.head
                .node(ID("headShape"), solid(p.fur), line(p.chin_line, 0.9)),
        ];
        if p.has_patches {
            let mut patches = vec![];
            patches.extend(shape(
                ID("headPatchA"),
                &s.head_patch_a,
                solid(p.patch_a),
                None,
            ));
            patches.extend(shape(
                ID("headPatchB"),
                &s.head_patch_b,
                solid(p.patch_b),
                None,
            ));
            let mask = Node::shape(ID("headMask"), s.head.path().clone(), solid(black()), None);
            head.push(
                Node::group(ID("headPatches"), patches).with_mask(Mask::Shapes(vec![mask].into())),
            );
        }
        head.extend(self.volume_layer(
            ID("headVolume"),
            s.head.path(),
            Rect::new(62.0, 34.0, 76.0, 56.0),
        ));
        if p.has_stripes {
            head.extend(shape(ID("stripes"), &s.stripes, None, line(p.stripe, 1.8)));
        }
        if p.has_muzzle {
            head.extend(shape(ID("muzzle"), &s.muzzle, solid(p.muzzle), None));
        }
        head
    }

    pub(super) fn head_group(&self, look: &LookParts) -> Node {
        let pose = &self.pose;
        let kept = &self.kept;
        let (ear_lt, ear_rt) = self.ear_transforms();
        let mut out = Vec::with_capacity(look.head.len() + 18);
        for (i, (group, props, anchor, t)) in [
            ("earL", "propsEarL", PropAnchor::LeftEar, ear_lt),
            ("earR", "propsEarR", PropAnchor::RightEar, ear_rt),
        ]
        .into_iter()
        .enumerate()
        {
            let mut ear = Vec::with_capacity(look.ears[i].len() + 1);
            ear.extend(look.ears[i].iter().cloned());
            ear.push(self.props_group(props, anchor));
            out.push(Node::group(ID(group), kept.ears[i].share(ear)).with_transform(transform(&t)));
        }
        out.extend(look.head.iter().cloned());
        let mouth = self.mouth();
        out.extend(mouth.open);
        out.extend(mouth.tongue);
        out.extend(mouth.fangs);
        out.extend(self.eyes().iter().cloned());
        // A content squint reads as "^ ^", never as a glowering slit.
        let open = clamp(pose.eye_open, 0.0, 1.3);
        let smile = clamp(pose.eye_smile, 0.0, 1.0);
        let content = Self::content(open, smile);
        if !(open >= 0.1 || content > 0.5) {
            out.extend(look.closed_eyes.clone());
        }
        out.extend(
            look.happy_eyes
                .as_ref()
                .map(|n| Node::group(ID("happyEyes"), n.clone()).with_opacity(content as f32)),
        );
        out.extend(look.nose.clone());
        if mouth.closed {
            out.extend(look.mouth_closed.clone());
        }
        for (id, part, angle, about) in [
            (
                "whiskersL",
                &look.whiskers[0],
                -pose.whiskers * 0.35,
                Point::new(86.0, 74.0),
            ),
            (
                "whiskersR",
                &look.whiskers[1],
                pose.whiskers * 0.35,
                Point::new(114.0, 74.0),
            ),
        ] {
            out.extend(part.as_ref().map(|n| {
                Node::group(ID(id), n.clone())
                    .with_transform(transform(&LayerKit::rotation(angle, about)))
            }));
        }
        out.push(look.accessories_head.clone());
        out.push(self.props_group("propsHead", PropAnchor::Head));
        Node::group(ID("headGroup"), kept.head.share(out))
            .with_transform(transform(&self.head_transform()))
    }

    /// How far the eyes have gone to a content "^ ^" squint (0 … 1).
    pub(super) fn content(open: f64, smile: f64) -> f64 {
        clamp((smile - 0.2) / 0.2, 0.0, 1.0) * clamp((0.8 - open) / 0.3, 0.0, 1.0)
    }

    /// The mouth: a soft trapezoid when yawning, with tongue and two small fangs.
    fn mouth(&self) -> Mouth {
        let p = &self.palette;
        let pose = &self.pose;
        let mo = clamp(pose.mouth_open, 0.0, 1.0);
        // The closed mouth is hidden once the mouth is open more than 0.06.
        let closed_hidden = mo > 0.06;
        let mut out = Mouth {
            closed: !closed_hidden,
            open: None,
            tongue: None,
            fangs: None,
        };
        let tongue = |path: MutablePath| shape_of(ID("tongue"), path.path(), solid(p.tongue), None);
        if mo > 0.06 {
            let top = 74.3;
            let (a, b, hgt) = (3.0 + 4.0 * mo, 2.0 + 2.4 * mo, 1.5 + 8.5 * mo);
            let r = min(2.5, hgt / 2.5);
            let (tl, tr) = (Point::new(100.0 - a, top), Point::new(100.0 + a, top));
            let (br, bl) = (
                Point::new(100.0 + b, top + hgt),
                Point::new(100.0 - b, top + hgt),
            );
            let mut m = MutablePath::new();
            m.move_to(Point::new(100.0, top));
            m.add_arc_tangent(tr, br, r);
            m.add_arc_tangent(br, bl, r);
            m.add_arc_tangent(bl, tl, r);
            m.add_arc_tangent(tl, tr, r);
            m.close_subpath();
            out.open = shape_of(ID("mouthOpen"), m.path(), solid(p.mouth_inside), None);
            out.tongue = tongue(LayerKit::ellipse(
                Point::new(100.0, top + hgt - 2.2 * mo * 0.7),
                0.65 * b,
                2.2 * mo,
            ));
            if mo > 0.5 {
                let mut f = MutablePath::new();
                for x in [tl.x + 1.8, tr.x - 1.8] {
                    f.move_to(Point::new(x - 0.65, top + 0.4));
                    f.add_line(Point::new(x + 0.65, top + 0.4));
                    f.add_line(Point::new(x, top + 2.4));
                    f.close_subpath();
                }
                out.fangs = shape_of(ID("fangs"), f.path(), solid(RGBA::gray(0.95, 1.0)), None);
            }
        } else if pose.tongue > 0.05 {
            out.tongue = tongue(LayerKit::ellipse(
                Point::new(100.0, 77.6 + pose.tongue * 0.8),
                2.1,
                1.1 + pose.tongue * 1.0,
            ));
        }
        out
    }
}

/// The mouth's layers this frame (`None`: hidden).
struct Mouth {
    closed: bool,
    open: Option<Node>,
    tongue: Option<Node>,
    fangs: Option<Node>,
}
