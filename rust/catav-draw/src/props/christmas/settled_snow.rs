//! `CatKit/Modules/Christmas/SettledSnow.swift`'s `SettledSnowDrawing` (the prop is
//! `catav_core::modules::christmas::settled_snow`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId, Nodes, Shared};
use crate::path::{Affine, MutablePath};
use crate::props::{masked_gradient, presence, shape, solid};
use crate::render::layer_kit::{LayerKit, transform};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Rect, Size};
use catav_core::layout::CatLayout;
use catav_core::math::{max, min};

const ID: fn(&'static str) -> NodeId = NodeId::new;

/// An ear cap: its layers (shadow, white, cool shade) and the point it grows from.
struct Cap {
    anchor: PropAnchor,
    id: &'static str,
    layers: Nodes,
    base: Point,
}

/// The signed-off settled snow: a soft bumpy drift along the keyboard's top edge (on the
/// keyboard, under the paws), and caps on the ear tips (on the ears, turning with them). The
/// drift builds over `DRIFT_TIME` from the first frame the snow was drawn in (kept while the
/// prop is away, lost with the drawing on a new keyboard); the caps follow the fill.
pub struct SettledSnowDrawing {
    c: Size,
    caps: Vec<Cap>,
    first_clock: Option<f64>,
    drawn_amount: f64,
    /// The drift's layers (shadow, white, cool shade) as last redrawn (`drift.path`,
    /// `driftMask.path`); none before the first draw.
    drift_layers: Nodes,
}

impl SettledSnowDrawing {
    pub const DRIFT_TIME: f64 = 1200.0;

    pub fn new(layout: &CatLayout) -> SettledSnowDrawing {
        let c = layout.canvas;
        let mut caps = vec![];
        for (anchor, id, cx, cy, tilt) in [
            (PropAnchor::LeftEar, "settledSnowEarL", 72.4, 23.4, -0.5),
            (PropAnchor::RightEar, "settledSnowEarR", 127.6, 23.4, 0.5),
        ] {
            let t = Affine::translation(cx, cy)
                .rotated(tilt)
                .translated_by(-cx, -cy);
            let mut ellipse = MutablePath::new();
            ellipse.add_ellipse(Rect::new(cx - 3.2, cy - 1.8, 6.4, 3.2));
            let cap = ellipse.copy_using(&t);
            let mut layers = vec![];
            layers.extend(shape(
                ID("capShadow"),
                &cap.copy_using(&Affine::translation(0.0, 0.7)),
                solid(RGBA::hex(0x5A6F84, 0.22)),
                None,
            ));
            layers.extend(shape(
                ID("capWhite"),
                &cap,
                solid(RGBA::hex(0xFBFDFF, 1.0)),
                None,
            ));
            layers.extend(Self::cool(ID("capCool"), c, &cap));
            caps.push(Cap {
                anchor,
                id,
                layers: Shared::new(layers),
                base: Point::new(cx, cy + 1.4),
            });
        }
        SettledSnowDrawing {
            c,
            caps,
            first_clock: None,
            drawn_amount: -1.0,
            drift_layers: Shared::new(vec![]),
        }
    }

    /// The cool shade over the snow's white, darker toward the bottom, masked to `path`.
    fn cool(id: NodeId, c: Size, path: &MutablePath) -> Option<Node> {
        masked_gradient(
            id,
            c,
            Point::new(0.5, 0.0),
            Point::new(0.5, 1.0),
            &[RGBA::hex(0xFFFFFF, 0.0), RGBA::hex(0xB9CCDD, 0.35)],
            None,
            path,
        )
    }

    /// The signed-off drift's bumps, their heights scaled by how much snow has settled.
    pub fn drift_path(amount: f64) -> MutablePath {
        let mut snow = MutablePath::new();
        snow.move_to(Point::new(21.0, 108.6));
        let mut x = 21.0;
        let mut k: i64 = 0;
        while x < 179.0 {
            let w = 5.0 + ((k * 37) % 5) as f64;
            let h = (1.4 + ((k * 53) % 4) as f64 * 0.35) * amount;
            snow.add_quad_curve(
                Point::new(min(x + w, 179.0), 108.6),
                Point::new(x + w / 2.0, 108.6 - h * 2.0),
            );
            x += w;
            k += 1;
        }
        snow.add_line(Point::new(179.0, 108.6 + amount));
        snow.add_line(Point::new(21.0, 108.6 + amount));
        snow.close_subpath();
        snow
    }
}

impl PropArt for SettledSnowDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        clock: f64,
    ) -> PropOutput {
        let first = self.first_clock.unwrap_or(clock);
        self.first_clock = Some(first);
        let amount = min(1.0, max(0.0, (clock - first) / Self::DRIFT_TIME));
        if (amount - self.drawn_amount).abs() > 0.002 {
            self.drawn_amount = amount;
            let path = Self::drift_path(amount);
            // The drift's layers change only with its outline.
            let mut keyboard = vec![];
            keyboard.extend(shape(
                ID("driftShadow"),
                &path.copy_using(&Affine::translation(0.0, 0.7)),
                solid(RGBA::hex(0x5A6F84, 0.22)),
                None,
            ));
            keyboard.extend(shape(
                ID("drift"),
                &path,
                solid(RGBA::hex(0xFBFDFF, 1.0)),
                None,
            ));
            keyboard.extend(Self::cool(ID("driftCool"), self.c, &path));
            self.drift_layers = Shared::new(keyboard);
        }
        let o = presence(pose) as f32;
        let mut nodes = vec![(
            PropAnchor::OnKeyboard,
            Node::group(ID("settledSnowDrift"), self.drift_layers.clone()).with_opacity(o),
        )];
        let s = min(max(pose.fill, 0.0), 1.0);
        for cap in &self.caps {
            let t = if s > 0.001 {
                LayerKit::scale(s, s, cap.base)
            } else {
                Affine::scale(0.0001, 0.0001)
            };
            nodes.push((
                cap.anchor,
                Node::group(ID(cap.id), cap.layers.clone())
                    .with_transform(transform(&t))
                    .with_opacity(o),
            ));
        }
        PropOutput {
            nodes,
            ..PropOutput::default()
        }
    }
}
