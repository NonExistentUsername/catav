//! Ducking and the props' drawings.

use super::{CatRenderer, ID};
use crate::display_list::Node;
use crate::scene::PropAnchor;
use catav_core::animation::pose::Pose;
use catav_core::geom::Rect;
use catav_core::math::min;

impl CatRenderer {
    /// The cat lowered by `duck` (body, head, arms, paws), with what's drawn over the keyboard cut
    /// off at its top edge while it ducks. Unducked, the pose is untouched and nothing is cut.
    pub(super) fn ducked(&mut self, pose: &Pose) -> Pose {
        // A NaN duck is no duck (the comparison is false).
        let ducking = pose.duck > 0.001;
        if !ducking {
            self.cut = None;
            return pose.clone();
        }
        let drop = pose.duck * Self::DUCK_DISTANCE;
        let mut p = pose.clone();
        p.body_lift += drop;
        p.head_offset.dy += drop;
        for paw in [&mut p.paw_l, &mut p.paw_r] {
            paw.target.y += drop;
            paw.shoulder.y += drop;
            paw.elbow.y += drop;
        }
        let rise = min(1.0, pose.duck / 0.15);
        let top = self.layout.keyboard_base(&self.geometry).min_y()
            + 1.5
            + Self::CUT_STARTS_BELOW * (1.0 - rise * rise * (3.0 - 2.0 * rise));
        self.cut = Some(Rect::new(
            -100.0,
            -200.0,
            self.layout.canvas.width + 200.0,
            top + 200.0,
        ));
        p
    }

    pub(super) fn apply_props(&mut self, pose: &Pose) {
        let Some(effects) = self.props.apply(&pose.props, &self.scene, &self.theme) else {
            return;
        };
        self.keyboard.set_lighting(effects.backlight, effects.lit);
        self.set_night(effects.night);
        // Something worn at the neck stands in for the theme's scarf or bow tie.
        self.neck_hidden = effects.neck_worn;
    }

    /// The shown props' parts at `anchor`, in a group named `id`.
    pub(super) fn props_group(&self, id: &'static str, anchor: PropAnchor) -> Node {
        let nodes = self.props.nodes(anchor, self.options.on_screen);
        Node::group(ID(id), self.kept.props[anchor.index()].share(nodes))
    }
}
