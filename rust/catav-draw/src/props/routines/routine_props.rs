//! `CatKit/Modules/Routines/RoutineProps.swift`'s `FoodBowlDrawing`, `LitterPuffsDrawing` and
//! `PaperClipDrawing` (the props are `catav_core::modules::routines::routine_props`).

use crate::color::RGBA;
use crate::display_list::{Node, NodeId};
use crate::path::{Affine, MutablePath};
use crate::props::{gradient, line, mask_of, presence, shape, solid};
use crate::render::layer_kit::{LayerKit, transform};
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropAnchor, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::props::PropState;
use catav_core::geom::{Point, Rect};
use catav_core::math::{max, min};
use catav_core::random::Random;
use std::f64::consts::PI;
use tiny_skia::Path;

const ID: fn(&'static str) -> NodeId = NodeId::new;

/// A small ceramic bowl in front of the cat (over its chin as it eats): cream glaze with a blue
/// band, a top-left rim highlight, an inner shadow, a mound of kibble that shrinks as it's
/// eaten, and a kibble or two hopping out at each bite. Pops in from its base; leaves by fading
/// down.
///
/// The mound is redrawn only when the fill moves more than 0.01 from the one it shows (map §4),
/// on the frames drawn.
pub struct FoodBowlDrawing {
    /// The shadow, the inside and its shade: under the mound.
    under: Vec<Node>,
    /// The body, its band and sheen, the rim's highlight: over the mound.
    over: Vec<Node>,
    base: Point,
    rim: Rect,
    /// `Activity.eatMeal.duration`.
    meal: f64,
    /// The fill the mound shows (−1 before the first draw).
    shown_fill: f64,
    /// The mound's top and shade, as last redrawn.
    mound: Option<Path>,
    mound_shade: Option<Path>,
}

impl FoodBowlDrawing {
    pub fn new(scene: &PropScene) -> FoodBowlDrawing {
        let c = scene.layout.canvas;
        let (cx, bottom) = (scene.keyboard.mid_x(), scene.keyboard.min_y() + 0.8);
        let base = Point::new(cx, bottom);
        let rim = Rect::new(cx - 12.0, bottom - 9.6, 24.0, 5.2);

        let mut under = vec![];
        under.extend(shape(
            ID("bowlShadow"),
            &LayerKit::ellipse(Point::new(cx + 0.6, bottom + 0.4), 10.5, 1.6),
            solid(RGBA::hex(0x000000, 0.28)),
            None,
        ));
        let mut inside = MutablePath::new();
        inside.add_ellipse(rim);
        under.extend(shape(
            ID("bowlInside"),
            &inside,
            solid(RGBA::hex(0xCDBFA6, 1.0)),
            None,
        ));
        let mut inside_shade = MutablePath::new();
        inside_shade.add_ellipse(rim.inset_by(2.0, 0.6).offset_by(0.0, -0.5));
        under.extend(shape(
            ID("bowlInsideShade"),
            &inside_shade,
            solid(RGBA::hex(0x6E5E48, 0.35)),
            None,
        ));

        let body_path = Self::body_path(rim, bottom);
        let mut over = vec![];
        over.extend(shape(
            ID("bowlBody"),
            &body_path,
            solid(RGBA::hex(0xF2EADB, 1.0)),
            line(RGBA::hex(0x9C8E78, 0.6), 0.3),
        ));
        if let (Some(band), Some(bm)) = (
            shape(
                ID("bowlBand"),
                &Self::band_path(rim, bottom),
                solid(RGBA::hex(0x3E6FB5, 1.0)),
                None,
            ),
            mask_of(ID("bowlBand"), &body_path),
        ) {
            over.push(band.with_mask(bm));
        }
        // Light from the upper left: a soft highlight on the left of the body, shade on the
        // right.
        if let (Some(sheen), Some(sm)) = (
            gradient(
                ID("bowlSheen"),
                c,
                Point::new(rim.min_x() / c.width, 0.5),
                Point::new(rim.max_x() / c.width, 0.5),
                &[
                    RGBA::hex(0xFFFFFF, 0.35),
                    RGBA::hex(0xFFFFFF, 0.0),
                    RGBA::hex(0x000000, 0.22),
                ],
                Some(&[0.0, 0.4, 1.0]),
            ),
            mask_of(ID("bowlSheen"), &body_path),
        ) {
            over.push(sheen.with_mask(sm));
        }
        let mut arc = MutablePath::new();
        arc.add_arc(
            Point::new(rim.mid_x(), rim.mid_y()),
            1.0,
            PI * 1.05,
            PI * 1.6,
            false,
        );
        let t = Affine::translation(rim.mid_x(), rim.mid_y())
            .scaled_by(rim.width() / 2.0, rim.height() / 2.0)
            .translated_by(-rim.mid_x(), -rim.mid_y());
        over.extend(shape(
            ID("bowlRimLine"),
            &arc.copy_using(&t),
            None,
            line(RGBA::hex(0xFFFFFF, 0.85), 0.55),
        ));
        FoodBowlDrawing {
            under,
            over,
            base,
            rim,
            meal: Activity::eat_meal().duration,
            shown_fill: -1.0,
            mound: None,
            mound_shade: None,
        }
    }

    /// A shallow bowl: the rim's front half curving down to a narrower foot.
    pub fn body_path(rim: Rect, bottom: f64) -> MutablePath {
        let mut p = MutablePath::new();
        let (cy, rx, ry) = (rim.mid_y(), rim.width() / 2.0, rim.height() / 2.0);
        p.move_to(Point::new(rim.min_x(), cy));
        // the rim's near half, left to right
        for k in 0..=24 {
            let a = PI - k as f64 / 24.0 * PI;
            p.add_line(Point::new(rim.mid_x() + a.cos() * rx, cy + a.sin() * ry));
        }
        p.add_curve(
            Point::new(rim.mid_x() + 7.5, bottom - 0.6),
            Point::new(rim.max_x() - 0.4, cy + 4.0),
            Point::new(rim.mid_x() + 9.5, bottom - 1.2),
        );
        p.add_line(Point::new(rim.mid_x() + 7.0, bottom));
        p.add_line(Point::new(rim.mid_x() - 7.0, bottom));
        p.add_line(Point::new(rim.mid_x() - 7.5, bottom - 0.6));
        p.add_curve(
            Point::new(rim.min_x(), cy),
            Point::new(rim.mid_x() - 9.5, bottom - 1.2),
            Point::new(rim.min_x() + 0.4, cy + 4.0),
        );
        p.close_subpath();
        p
    }

    /// A blue band around the middle of the bowl, curving with it.
    pub fn band_path(rim: Rect, _bottom: f64) -> MutablePath {
        let mut p = MutablePath::new();
        let (cy, rx, ry) = (
            rim.mid_y() + 2.6,
            rim.width() / 2.0 + 0.2,
            rim.height() / 2.0,
        );
        p.move_to(Point::new(rim.min_x() - 1.0, cy));
        for k in 0..=24 {
            let a = PI - k as f64 / 24.0 * PI;
            p.add_line(Point::new(rim.mid_x() + a.cos() * rx, cy + a.sin() * ry));
        }
        for k in 0..=24 {
            let a = k as f64 / 24.0 * PI;
            p.add_line(Point::new(
                rim.mid_x() + a.cos() * rx,
                cy + 1.5 + a.sin() * ry,
            ));
        }
        p.close_subpath();
        p
    }

    /// A mound of kibble heaped above the rim's back half, its height by `amount` (1 full, 0
    /// empty): its top and its shade.
    pub fn mound_paths(rim: Rect, amount: f64) -> (MutablePath, MutablePath) {
        let (mut top, mut shade) = (MutablePath::new(), MutablePath::new());
        let heaped = amount > 0.02;
        if !heaped {
            return (top, shade);
        }
        let mut rng = Random::new(77);
        let (h, w) = (3.6 * amount, rim.width() * (0.55 + 0.35 * amount));
        for _ in 0..(10.0 + 16.0 * amount) as i64 {
            let u = rng.in_closed(-1.0..=1.0);
            let v = rng.in_closed(0.0..=1.0);
            let x = rim.mid_x() + u * w / 2.0;
            let y = rim.mid_y() - v * h * (1.0 - u * u) + 0.4;
            let r = Rect::new(x - 0.85, y - 0.6, 1.7, 1.2);
            shade.add_ellipse(r.offset_by(0.2, 0.3));
            top.add_ellipse(r);
        }
        (top, shade)
    }
}

impl PropArt for FoodBowlDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        if (pose.fill - self.shown_fill).abs() > 0.01 {
            self.shown_fill = pose.fill;
            let (top, shade) = Self::mound_paths(self.rim, pose.fill);
            self.mound = top.path();
            self.mound_shade = shade.path();
        }
        // A kibble or two hops out on bites (the clip munches from 2.4 s, in three spells).
        let elapsed = (1.0 - pose.fill) * self.meal;
        let munching = (2.6..9.4).contains(&elapsed)
            || (12.6..19.2).contains(&elapsed)
            || (22.4..26.8).contains(&elapsed);
        let mut hops = MutablePath::new();
        if munching {
            let u = elapsed % 0.76 / 0.5;
            if u < 1.0 {
                let side = if (elapsed / 0.76) as i64 % 2 == 0 {
                    1.0
                } else {
                    -1.0
                };
                let x = self.rim.mid_x() + side * (3.0 + 4.0 * u);
                let y = self.rim.min_y() + 1.0 - 5.0 * (4.0 * u * (1.0 - u));
                hops.add_ellipse(Rect::new(x - 0.7, y - 0.55, 1.4, 1.1));
            }
        }
        let mut layers = self.under.clone();
        let mound = |id, path: &Option<Path>, hex| {
            path.as_ref()
                .map(|p| Node::shape(ID(id), p.clone(), solid(RGBA::hex(hex, 1.0)), None))
        };
        layers.extend(mound("bowlMoundShade", &self.mound_shade, 0x5A3518));
        layers.extend(mound("bowlMound", &self.mound, 0x9A6234));
        layers.extend(self.over.iter().cloned());
        layers.extend(shape(
            ID("bowlHops"),
            &hops,
            solid(RGBA::hex(0x9A6234, 1.0)),
            line(RGBA::hex(0x4A2C14, 0.6), 0.2),
        ));
        let t = LayerKit::scale(pose.shown, pose.shown, self.base)
            .concatenating(&LayerKit::translation(0.0, 3.0 * pose.leaving));
        let group = Node::group(ID("foodBowl"), layers)
            .with_transform(transform(&t))
            .with_opacity((1.0 - pose.leaving) as f32);
        PropOutput {
            nodes: vec![(PropAnchor::Foreground, group)],
            ..PropOutput::default()
        }
    }
}

/// Puffs of sand-colored litter rising above the keyboard's top edge from behind it, three per
/// scratch (the clip scratches from 5 s to 9 s), with a few grains arcing up and back. A pure
/// function of the fill (the seconds into the trip).
pub struct LitterPuffsDrawing {
    edge: f64,
    center: f64,
}

impl LitterPuffsDrawing {
    pub const SCRATCHES: [f64; 6] = [5.0, 5.6, 6.3, 7.0, 7.8, 8.5];

    pub fn new(scene: &PropScene) -> LitterPuffsDrawing {
        LitterPuffsDrawing {
            edge: scene.keyboard.min_y(),
            center: scene.keyboard.mid_x(),
        }
    }
}

impl PropArt for LitterPuffsDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let (edge, center) = (self.edge, self.center);
        let t = pose.fill;
        let (mut p, mut tp, mut g) = (MutablePath::new(), MutablePath::new(), MutablePath::new());
        for (i, s) in Self::SCRATCHES.iter().enumerate() {
            let scratching = t >= *s && t < s + 0.9;
            if !scratching {
                continue;
            }
            let u = (t - s) / 0.9;
            let mut rng = Random::new((i as u64).wrapping_add(41));
            // puffs billow up, grow, and thin out at the end
            for _ in 0..4 {
                let x = center + rng.in_closed(-18.0..=18.0) + u * rng.in_closed(-3.0..=3.0);
                let rise = rng.in_closed(10.0..=17.0);
                let y = edge + 4.0 - rise * (1.0 - (1.0 - u) * (1.0 - u));
                let fade = if u < 0.65 {
                    1.0
                } else {
                    max(0.0, 1.0 - (u - 0.65) / 0.35)
                };
                let r = (2.4 + 3.6 * u) * fade;
                let visible = r > 0.2;
                if !visible {
                    continue;
                }
                p.add_ellipse(Rect::new(x - r, y - r * 0.8, 2.0 * r, 1.6 * r));
                tp.add_ellipse(Rect::new(x - r * 0.75, y - r * 0.85, 1.3 * r, 0.75 * r));
            }
            // a few grains arc up and fall back behind the keyboard
            for _ in 0..6 {
                let x0 = center + rng.in_closed(-14.0..=14.0);
                let vx = rng.in_closed(-10.0..=10.0);
                let vy = rng.in_closed(18.0..=28.0);
                let tt = u * 0.9;
                let (x, y) = (x0 + vx * tt, edge + 2.0 - vy * tt + 34.0 * tt * tt);
                g.add_ellipse(Rect::new(x - 0.5, y - 0.5, 1.0, 1.0));
            }
        }
        let mut layers = vec![];
        layers.extend(shape(
            ID("litterPuffs"),
            &p,
            solid(RGBA::hex(0xD8C7A3, 0.8)),
            None,
        ));
        layers.extend(shape(
            ID("litterTops"),
            &tp,
            solid(RGBA::hex(0xF1E7D0, 0.7)),
            None,
        ));
        layers.extend(shape(
            ID("litterGrains"),
            &g,
            solid(RGBA::hex(0xBFA97E, 1.0)),
            None,
        ));
        let group = Node::group(ID("litter"), layers).with_opacity(presence(pose) as f32);
        PropOutput {
            nodes: vec![(PropAnchor::Scene, group)],
            ..PropOutput::default()
        }
    }
}

/// A small steel paper clip (two nested rounded loops, a light edge on top), lying on the
/// keyboard's top edge right of center. Wobbles at each bat (3 s, 6 s), slides right at the
/// nudge (10 s), then drops behind the keyboard and fades by 12 s.
pub struct PaperClipDrawing {
    clip: Vec<Node>,
    rest: Point,
}

impl PaperClipDrawing {
    pub fn new(scene: &PropScene) -> PaperClipDrawing {
        let rest = Point::new(124.0, scene.keyboard.min_y() - 1.4);
        let outer = Rect::new(rest.x - 4.6, rest.y - 1.3, 9.2, 2.6);
        let inner = Rect::new(rest.x - 3.4, rest.y - 0.65, 6.6, 1.3);
        let mut path = MutablePath::new();
        path.add_rounded_rect(outer, 0.9, 0.9);
        path.add_rounded_rect(inner, 0.45, 0.45);
        let mut clip = vec![];
        clip.extend(shape(
            ID("paperClipShadow"),
            &path,
            None,
            line(RGBA::hex(0x05070A, 0.85), 1.05),
        ));
        clip.extend(shape(
            ID("paperClipWire"),
            &path,
            None,
            line(RGBA::hex(0xD3DBE4, 1.0), 0.6),
        ));
        let mut top = MutablePath::new();
        top.move_to(Point::new(outer.min_x() + 1.0, outer.min_y() + 0.05));
        top.add_line(Point::new(outer.max_x() - 1.4, outer.min_y() + 0.05));
        clip.extend(shape(
            ID("paperClipGlint"),
            &top,
            None,
            line(RGBA::hex(0xFFFFFF, 0.95), 0.25),
        ));
        PaperClipDrawing { clip, rest }
    }
}

impl PropArt for PaperClipDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let e = pose.fill;
        let (mut dx, mut dy, mut angle, mut alpha) = (0.0, 0.0, 0.0, 1.0);
        for bat in [3.0, 6.0] {
            if e >= bat && e < bat + 0.5 {
                let u = (e - bat) / 0.5;
                angle = (u * PI * 3.0).sin() * (1.0 - u) * 0.25;
                dx = u * 0.6;
            }
        }
        if e >= 6.5 {
            dx = 0.6;
        }
        if e >= 10.0 {
            let u = min(1.0, (e - 10.0) / 0.6);
            dx = 0.6 + 5.0 * u;
            angle = 0.3 * u;
        }
        if e >= 10.6 {
            let u = min(1.0, (e - 10.6) / 1.4);
            dy = 30.0 * (u * u);
            angle = 0.3 + 1.4 * u;
            alpha = 1.0 - u;
        }
        let rest = self.rest;
        let t = Affine::translation(rest.x + dx, rest.y + dy)
            .rotated(angle)
            .translated_by(-rest.x, -rest.y);
        let opacity = alpha * min(1.0, max(0.0, pose.shown)) * (1.0 - pose.leaving);
        let group = Node::group(ID("paperClip"), self.clip.clone())
            .with_transform(transform(&t))
            .with_opacity(opacity as f32);
        PropOutput {
            nodes: vec![(PropAnchor::Scene, group)],
            ..PropOutput::default()
        }
    }
}
