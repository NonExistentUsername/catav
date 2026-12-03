//! `CatKit/Render/CatRenderer.swift`: the cat, its keyboard and its props as a layer tree, here a
//! display list.
//!
//! Visual language: planes are separated by value, not outlines. The body is a shade darker than
//! the head and forelegs, one directional rim light traces only the outer silhouette, and soft
//! gradients give volume.
//!
//! Swift keeps a `CALayer` tree and `apply(_:)` updates transforms and a few paths each frame.
//! Here `apply` does what changes drawing state (ducking, the props' drawings, the keyboard's
//! lighting, night) and keeps the pose; the display list is built from that state the first time
//! it is asked for after a change ([`CatRenderer::display_list`]), which is the tree Swift's layers
//! hold at that moment. The tree, back to front:
//!
//! - `canvas`: `propsBackdrop`, `shadowGroup` (the ground shadows), `lower` (cut while ducking:
//!   rim light, tail, body), `propsScene`, the keyboard, `propsOnKeyboard`, `upper` (cut while
//!   ducking: head, forelegs, paw props), `fx` (pop-ups and the Zzz, Task 9), `propsForeground`.
//!
//! Under `render(in:)` (`RenderOptions::on_screen` false, the parity reference) shadows come
//! from what is drawn, so the ground shadows, which draw nothing, cast nothing, and the forelegs
//! draw in sublayer order. On screen the shadows use their paths and the forelegs sort by
//! `zPosition`, as Core Animation does.

use crate::animations::{BubbleSpec, PopupTrack, ZzzTrack};
use crate::color::RGBA;
use crate::display_list::{DisplayList, Mask, Node, NodeId, Nodes, Paint, Shadow, Shared, Stroke};
use crate::fonts::NoText;
use crate::path::{MutablePath, Union, union_outline};
use crate::raster::Fonts;
use crate::render::accessory_layers::AccessoryLayers;
use crate::render::keyboard_layers::KeyboardLayers;
use crate::render::layer_kit::{LayerKit, transform};
use crate::render::memo::{Memo, SharedList};
use crate::render::prop_layers::{PropArtRegistry, PropDrawings};
use crate::renderer::RenderOptions;
use crate::scene::{PropAnchor, PropScene};
use crate::theme::{CatPalette, CatTheme};
use catav_core::animation::pose::Pose;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::paw_planner::Paw;
use catav_core::behavior::props::PropID;
use catav_core::geom::{Point, Rect, Vector, clamp, lerp};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::KeyboardGeometry;
use catav_core::layout::CatLayout;
use catav_core::math::{max, min};
use catav_core::modules::night_eyes::night_eyes_module::NightEyesModule;
use catav_core::session::Popup;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};
use tiny_skia::Path;

/// The paths that never change.
struct Statics {
    head: Union,
    body: Path,
    chest: Option<Path>,
    body_patches: Option<Path>,
    head_patch_a: Option<Path>,
    head_patch_b: Option<Path>,
    stripes: Option<Path>,
    muzzle: Option<Path>,
    ear_l: Option<Path>,
    ear_r: Option<Path>,
    ear_l_inner: Option<Path>,
    ear_r_inner: Option<Path>,
    closed_eyes: Option<Path>,
    happy_eyes: Option<Path>,
    nose: Option<Path>,
    mouth_closed: Option<Path>,
    whiskers_l: Option<Path>,
    whiskers_r: Option<Path>,
    /// Per eye: the iris (also the content's mask) and the night glow.
    iris: [Option<Path>; 2],
    glow: [Option<Path>; 2],
    /// The whole canvas, which each foreleg's gradient fills.
    canvas: Option<Shared<Path>>,
}

pub struct CatRenderer {
    layout: CatLayout,
    geometry: KeyboardGeometry,
    theme: CatTheme,
    palette: CatPalette,
    /// Night's dimming now (0 … 1, in 1/32 steps).
    night: f64,
    /// Points per canvas unit (`layout(bounds:scale:)`): the pop-up's font follows it (Task 9).
    display_scale: f64,
    options: RenderOptions,
    keyboard: KeyboardLayers,
    accessories: AccessoryLayers,
    /// Whether the theme's own scarf or bow tie is hidden (a neck prop stands in for it).
    neck_hidden: bool,
    props: PropDrawings,
    scene: PropScene,
    /// The last pose drawn, ducked.
    pose: Pose,
    /// The cut-off over the keyboard while ducking (`upperCut`/`lowerCut`'s rect).
    cut: Option<Rect>,
    /// A theme change between frames recolors the forelegs as resting ones until the next frame
    /// (`applyPalette` outside `apply`).
    arms_repainted: bool,
    statics: Statics,
    list: OnceCell<DisplayList>,
    /// The list's parts as last built, kept while what they are built from stays the same.
    kept: Kept,
    /// The clock of the frame being drawn, and what Core Animation animates off it: the bubbles
    /// and the z's (on screen only; `render(in:)` never shows them).
    clock: f64,
    popups: PopupTrack,
    zzz: ZzzTrack,
    /// Measures a bubble's text.
    fonts: Arc<dyn Fonts + Send + Sync>,
}

/// The display list's parts kept from the frame that built them (`memo`): a part comes back as
/// the very one of the last frame while what it is built from stays the same, and each list of
/// children while it is equal to the last.
#[derive(Default)]
struct Kept {
    look: Memo<(CatPalette, CatTheme), Arc<LookParts>>,
    /// The ground shadows, by whether they're on screen and where the keyboard is.
    shadows: Memo<(bool, Rect), Node>,
    eyes: Memo<EyeKey, Nodes>,
    /// Each eye's glow, iris and mask, by the iris color and the night's glow; and its lids,
    /// by their colors, how open the eye is, the smile and the tilt. While the eyes follow the
    /// paws only the pupils and glints are drawn again.
    eye_still: [Memo<(RGBA, f32), EyeStill>; 2],
    eye_lids: [Memo<LidsKey, EyeLids>; 2],
    root: SharedList,
    canvas: SharedList,
    lower: SharedList,
    rim_mask: SharedList,
    rim_head: SharedList,
    body: SharedList,
    upper: SharedList,
    head: SharedList,
    ears: [SharedList; 2],
    fx: SharedList,
    /// Each anchor's props, by `PropAnchor::index`.
    props: [SharedList; PropAnchor::COUNT],
}

/// The parts of the cat only its look (palette and theme) decides: built once per look, then
/// shared by every frame.
#[derive(PartialEq)]
struct LookParts {
    /// The rim light's gradient (`rimFill`), and what masks it: the body's stroke, each ear's
    /// and the head's.
    rim_fill: Option<Nodes>,
    rim_body: Nodes,
    rim_ears: [Option<Nodes>; 2],
    rim_head: Node,
    /// The body's fur, patches, chest and volume, back to front.
    body: Vec<Node>,
    accessories_neck: Node,
    /// Each ear's outer and inner shapes.
    ears: [Vec<Node>; 2],
    /// The head's fur, patches, volume, stripes and muzzle, back to front.
    head: Vec<Node>,
    closed_eyes: Option<Node>,
    happy_eyes: Option<Nodes>,
    nose: Option<Node>,
    mouth_closed: Option<Node>,
    whiskers: [Option<Nodes>; 2],
    accessories_head: Node,
}

/// An eye's glow, iris and the mask of its content.
type EyeStill = (Option<Node>, Option<Node>, Option<Mask>);

/// An eye's lower lid (when shown), upper lid and lid edge.
type EyeLids = (Option<Node>, Option<Node>, Option<Node>);

/// What the lids are drawn from: the fur and lid edge colors, how open the eye is (up to 1), the
/// smile and the lids' tilt.
type LidsKey = (RGBA, RGBA, f64, f64, f64);

/// What the eyes are drawn from.
#[derive(Clone, Copy, PartialEq)]
struct EyeKey {
    palette: CatPalette,
    eye_open: f64,
    eye_smile: f64,
    pupil: f64,
    gaze: Vector,
    lid_tilt: f64,
    glow: f32,
}

const ID: fn(&'static str) -> NodeId = NodeId::new;

fn solid(c: RGBA) -> Option<Paint> {
    Some(Paint::Solid(c))
}

fn line(color: RGBA, width: f64) -> Option<Stroke> {
    Some(Stroke {
        width: width as f32,
        color,
        dash: None,
    })
}

fn black() -> RGBA {
    RGBA::gray(0.0, 1.0)
}

/// A `CAShapeLayer`: `None` when its path draws nothing.
fn shape(
    id: NodeId,
    path: &Option<Path>,
    fill: Option<Paint>,
    stroke: Option<Stroke>,
) -> Option<Node> {
    Some(Node::shape(id, path.clone()?, fill, stroke))
}

/// The same with a path drawn for it (this frame's): taken, not copied.
fn shape_of(
    id: NodeId,
    path: Option<impl Into<Shared<Path>>>,
    fill: Option<Paint>,
    stroke: Option<Stroke>,
) -> Option<Node> {
    Some(Node::shape(id, path?, fill, stroke))
}

impl CatRenderer {
    /// How far the cat drops when fully ducked: enough to take the ear tips, and a Santa hat's
    /// tip, below the keyboard's top edge.
    pub const DUCK_DISTANCE: f64 = 104.0;
    /// While the cat starts to duck, the cut-off starts this far below the keyboard's top edge
    /// (under the resting paws) and rises to it, so the paws slip behind the edge instead of
    /// being sliced.
    pub const CUT_STARTS_BELOW: f64 = 8.0;
    pub const IRIS_RX: f64 = 6.2;
    pub const IRIS_RY: f64 = 6.4;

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

    /// `CatRenderer(geometry:theme:layout:catalog:)`: the resting cat, already drawn once. `art`
    /// draws the catalog's props.
    pub fn new(
        geometry: KeyboardGeometry,
        theme: CatTheme,
        layout: CatLayout,
        catalog: &BehaviorCatalog,
        art: PropArtRegistry,
    ) -> CatRenderer {
        let palette = theme.palette();
        let catalog_props: Vec<PropID> = catalog.props().iter().map(|p| p.id()).collect();
        let mut r = CatRenderer {
            keyboard: KeyboardLayers::new(geometry.clone(), layout, palette),
            accessories: AccessoryLayers::new(layout),
            neck_hidden: false,
            props: PropDrawings::new(art, catalog_props),
            scene: PropScene::new(&layout, &geometry),
            pose: Pose::new(&layout),
            cut: None,
            arms_repainted: false,
            statics: Self::statics(&layout),
            list: OnceCell::new(),
            kept: Kept::default(),
            clock: 0.0,
            popups: PopupTrack::new(),
            zzz: ZzzTrack::new(),
            fonts: Arc::new(NoText),
            layout,
            geometry,
            theme,
            palette,
            night: 0.0,
            display_scale: 0.9,
            options: RenderOptions::default(),
        };
        r.apply_palette();
        r.apply(&Pose::new(&layout));
        r
    }

    fn statics(layout: &CatLayout) -> Statics {
        let p = Point::new;
        let mut chest = MutablePath::new();
        chest.move_to(p(87.0, 90.0));
        chest.add_curve(p(100.0, 121.0), p(89.0, 102.0), p(92.0, 118.0));
        chest.add_curve(p(113.0, 90.0), p(108.0, 118.0), p(111.0, 102.0));
        chest.add_curve(p(87.0, 90.0), p(106.0, 95.0), p(94.0, 95.0));
        let mut patch_a = MutablePath::new();
        patch_a.add_path(
            &LayerKit::ellipse(Point::ZERO, 21.0, 17.0),
            &crate::path::Affine::rotation(-0.35)
                .concatenating(&crate::path::Affine::translation(78.0, 43.0)),
        );
        let mut stripes = MutablePath::new();
        for (a, b) in [
            ((95.0, 39.0), (96.0, 45.0)),
            ((100.0, 37.5), (100.0, 44.5)),
            ((105.0, 39.0), (104.0, 45.0)),
            ((70.0, 58.0), (76.0, 59.5)),
            ((70.5, 63.0), (76.0, 63.5)),
            ((130.0, 58.0), (124.0, 59.5)),
            ((129.5, 63.0), (124.0, 63.5)),
        ] {
            stripes.move_to(p(a.0, a.1));
            stripes.add_line(p(b.0, b.1));
        }
        let mut closed = MutablePath::new();
        let mut happy = MutablePath::new();
        for e in [layout.eye_l, layout.eye_r] {
            closed.move_to(p(e.x - 4.6, e.y + 0.6));
            closed.add_quad_curve(p(e.x + 4.6, e.y + 0.6), p(e.x, e.y + 4.4));
            happy.move_to(p(e.x - 4.6, e.y + 1.4));
            happy.add_quad_curve(p(e.x + 4.6, e.y + 1.4), p(e.x, e.y - 3.0));
        }
        let mut nose = MutablePath::new();
        nose.move_to(p(97.2, 70.5));
        nose.add_quad_curve(p(102.8, 70.5), p(100.0, 69.7));
        nose.add_quad_curve(p(100.0, 73.9), p(101.2, 73.3));
        nose.add_quad_curve(p(97.2, 70.5), p(98.8, 73.3));
        let mut mouth = MutablePath::new();
        mouth.move_to(p(100.0, 73.9));
        mouth.add_quad_curve(p(95.5, 76.5), p(99.0, 77.1));
        mouth.move_to(p(100.0, 73.9));
        mouth.add_quad_curve(p(104.5, 76.5), p(101.0, 77.1));
        let eye = |c: Point, grow: f64| {
            LayerKit::ellipse(c, Self::IRIS_RX + grow, Self::IRIS_RY + grow).path()
        };
        Statics {
            head: Self::head_path().clone(),
            body: Self::body_path(),
            chest: chest.path(),
            body_patches: LayerKit::ellipse(p(118.0, 98.0), 15.0, 10.0).path(),
            head_patch_a: patch_a.path(),
            head_patch_b: LayerKit::ellipse(p(121.0, 45.0), 13.0, 10.0).path(),
            stripes: stripes.path(),
            muzzle: LayerKit::ellipse(p(100.0, 75.0), 11.5, 7.4).path(),
            ear_l: Self::ear_path(true, false),
            ear_r: Self::ear_path(false, false),
            ear_l_inner: Self::ear_path(true, true),
            ear_r_inner: Self::ear_path(false, true),
            closed_eyes: closed.path(),
            happy_eyes: happy.path(),
            nose: nose.path(),
            mouth_closed: mouth.path(),
            whiskers_l: Self::whisker_path(-1.0),
            whiskers_r: Self::whisker_path(1.0),
            iris: [eye(layout.eye_l, 0.0), eye(layout.eye_r, 0.0)],
            glow: [eye(layout.eye_l, 0.6), eye(layout.eye_r, 0.6)],
            canvas: crate::path::rect(Rect::new(
                0.0,
                0.0,
                layout.canvas.width,
                layout.canvas.height,
            ))
            .map(Shared::new),
        }
    }

    // MARK: - Public API

    /// `layout(bounds:scale:)`: the view's bounds (points) and backing scale. Key labels are
    /// specks at Small; at Medium they stay quiet so the pop-up carries the letter. Where the
    /// canvas lands is the rasterizer's base transform, not the renderer's.
    pub fn layout(&mut self, bounds: Rect, _scale: f64) {
        let k = bounds.width() / self.layout.canvas.width;
        self.display_scale = k;
        let w = bounds.width();
        self.keyboard.set_label_opacity(if w < 160.0 {
            0.0
        } else if w < 220.0 {
            0.55
        } else {
            1.0
        });
        self.changed();
    }

    pub fn set_theme(&mut self, t: CatTheme) {
        self.theme = t;
        self.palette = t.palette().dimmed(self.night);
        self.apply_palette();
        self.arms_repainted = true;
        self.changed();
    }

    /// The keyboard drawn.
    pub fn geometry(&self) -> &KeyboardGeometry {
        &self.geometry
    }

    /// A new keyboard: rebuilt, and every prop drawing dropped (they're made again next frame).
    pub fn set_geometry(&mut self, g: KeyboardGeometry) {
        self.geometry = g.clone();
        self.keyboard.set_geometry(g);
        self.props.clear();
        self.scene = PropScene::new(&self.layout, &self.geometry);
        self.changed();
    }

    pub fn set_labels(&mut self, labels: BTreeMap<KeyCode, String>) {
        self.keyboard.set_labels(labels);
        self.changed();
    }

    pub fn set_key(&mut self, code: KeyCode, down: bool) {
        self.keyboard.set_down(code, down);
        self.changed();
    }

    /// How the display list is drawn: on screen or as `render(in:)` does, with or without text.
    pub fn set_options(&mut self, options: RenderOptions) {
        if options != self.options {
            self.options = options;
            self.changed();
        }
    }

    pub fn options(&self) -> RenderOptions {
        self.options
    }

    /// The clock of the frame about to be drawn (the session's `now()`): what the animations
    /// that Core Animation runs off the layer tree are read at. Set before `apply` and
    /// `set_key`.
    pub fn set_clock(&mut self, now: f64) {
        self.clock = now;
        self.keyboard.set_clock(now);
        self.changed();
    }

    /// What measures a pop-up's text to size its bubble. Without any (`NoText`, the default)
    /// a bubble is as wide as it is tall.
    pub fn set_fonts(&mut self, fonts: Arc<dyn Fonts + Send + Sync>) {
        self.fonts = fonts;
    }

    /// The session's pop-ups at the clock set: a new one pops a bubble over its key
    /// (`CatRenderer.pop`) and the one before it yields; the bubbles over are dropped.
    pub fn apply_popups(&mut self, popups: &[Popup]) {
        let (keyboard, fonts, palette, scale) = (
            &self.keyboard,
            &*self.fonts,
            self.palette,
            self.display_scale,
        );
        self.popups.advance(self.clock, popups, |p| {
            let rect = keyboard.frame(p.code)?;
            Some(BubbleSpec::new(
                p.text.clone(),
                rect,
                scale,
                fonts,
                palette.popup_fill,
                palette.popup_text,
            ))
        });
        self.changed();
    }

    /// Drops every bubble and the text it holds (see [`Renderer::clear_popups`]).
    pub fn clear_popups(&mut self) {
        self.popups.clear();
        self.changed();
    }

    /// Bubbles on show (`activePopupCount`).
    pub fn popup_count(&self) -> usize {
        self.popups.count()
    }

    /// Draws a frame of the cat: ducking, the props (their drawing state advances once), the
    /// keyboard's lighting and night; the rest follows from the pose when the list is built.
    pub fn apply(&mut self, unducked: &Pose) {
        let pose = self.ducked(unducked);
        self.apply_props(&pose);
        self.pose = pose;
        self.arms_repainted = false;
        // The Zzz drift up from beside the head while `pose.zzz` (`updateZzz`).
        let (asleep, head) = (self.pose.zzz, self.pose.head_offset);
        self.zzz.advance(self.clock, asleep, head, self.palette.zzz);
        self.changed();
    }

    /// The picture now.
    pub fn display_list(&self) -> &DisplayList {
        self.list.get_or_init(|| self.build())
    }

    fn changed(&mut self) {
        self.list.take();
    }

    // MARK: - Test hooks

    pub fn key_layer_count(&self) -> usize {
        self.keyboard.key_count()
    }

    /// Keys currently drawn pressed.
    pub fn down_keys(&self) -> &BTreeSet<KeyCode> {
        self.keyboard.down()
    }

    /// The keyboard's lighting from props.
    pub fn keyboard_backlight(&self) -> f64 {
        self.keyboard.backlight()
    }

    pub fn lit_keys(&self) -> &BTreeMap<KeyCode, RGBA> {
        self.keyboard.lit()
    }

    /// Night's dimming now.
    pub fn night_amount(&self) -> f64 {
        self.night
    }

    /// The eyes' night glow.
    pub fn eye_glow_opacity(&self) -> f32 {
        min(1.0, self.night / NightEyesModule::DIM) as f32
    }

    pub fn key_fill(&self, code: KeyCode) -> Option<RGBA> {
        self.keyboard.key_fill(code)
    }

    pub fn underglow_opacity(&self) -> f32 {
        self.keyboard.underglow_opacity()
    }

    pub fn legend_color(&self, code: KeyCode) -> Option<RGBA> {
        self.keyboard.legend_color(code)
    }

    pub fn legend_repaints(&self) -> usize {
        self.keyboard.legend_repaints()
    }

    pub fn set_lighting(&mut self, backlight: f64, keys: BTreeMap<KeyCode, RGBA>) {
        self.keyboard.set_lighting(backlight, keys);
        self.changed();
    }

    /// A key's frame on the canvas, strip slots included (where its pop-up floats).
    pub fn key_frame(&self, code: KeyCode) -> Option<Rect> {
        self.keyboard.frame(code)
    }

    /// Where the head's pivot is drawn, in canvas units.
    pub fn head_position(&self) -> Point {
        self.head_transform().apply(self.layout.head_pivot)
    }

    /// The cut-off while ducking.
    pub fn upper_mask(&self) -> Option<Rect> {
        self.cut
    }

    /// Whether the theme's own neck accessory (scarf, bow tie) is drawn.
    pub fn theme_neck_shown(&self) -> bool {
        !self.neck_hidden
    }

    /// Whether a prop has a drawing (it has been shown since the keyboard last changed).
    pub fn has_prop_drawing(&self, id: PropID) -> bool {
        self.props.has_drawing(id)
    }

    /// Where a prop's drawing puts its parts, if it has a drawing (`propDrawing(id)?.parts`).
    pub fn prop_anchors(&self, id: PropID) -> Option<Vec<PropAnchor>> {
        self.props.anchors(id)
    }

    /// Points per canvas unit, as last laid out.
    pub fn display_scale(&self) -> f64 {
        self.display_scale
    }

    // MARK: - Internals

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

    fn ear_path(left: bool, inner: bool) -> Option<Path> {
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

    fn whisker_path(s: f64) -> Option<Path> {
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

    /// The cat lowered by `duck` (body, head, arms, paws), with what's drawn over the keyboard cut
    /// off at its top edge while it ducks. Unducked, the pose is untouched and nothing is cut.
    fn ducked(&mut self, pose: &Pose) -> Pose {
        // Swift's `guard pose.duck > 0.001`: a NaN duck is no duck.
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

    fn apply_props(&mut self, pose: &Pose) {
        let Some(effects) = self.props.apply(&pose.props, &self.scene, &self.theme) else {
            return;
        };
        self.keyboard.set_lighting(effects.backlight, effects.lit);
        self.set_night(effects.night);
        // Something worn at the neck stands in for the theme's scarf or bow tie.
        self.neck_hidden = effects.neck_worn;
    }

    /// Night (0 … 1): the fur and keyboard dim, the eyes glow. Applied only when it changes, in
    /// 1/32 steps (a dusk takes about forty minutes).
    pub fn set_night(&mut self, n: f64) {
        let q = (min(1.0, max(0.0, n)) * 32.0).round() / 32.0;
        if q == self.night {
            return;
        }
        self.night = q;
        self.palette = self.theme.palette().dimmed(q);
        self.apply_palette();
        self.changed();
    }

    /// What `applyPalette` stores beyond the palette itself: the keyboard's colors and the
    /// accessory's layers (rebuilt). Every other color is read from the palette when the list is
    /// built.
    fn apply_palette(&mut self) {
        self.keyboard.set_palette(self.palette);
        self.accessories.apply(self.theme.accessory, &self.palette);
    }

    // MARK: - Transforms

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

    fn head_transform(&self) -> crate::path::Affine {
        let pose = &self.pose;
        let ht = LayerKit::rotation(pose.head_tilt, self.layout.head_pivot);
        ht.concatenating(&LayerKit::translation(
            pose.head_offset.dx,
            pose.head_offset.dy,
        ))
    }

    /// The ears rotate within a natural range; flattened ears drop and spread ("airplane ears").
    fn ear_transforms(&self) -> (crate::path::Affine, crate::path::Affine) {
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

    // MARK: - The display list

    fn build(&self) -> DisplayList {
        let kept = &self.kept;
        let look = self.look();
        let canvas = vec![
            self.props_group("propsBackdrop", PropAnchor::Backdrop),
            kept.shadows.get(
                (
                    self.options.on_screen,
                    self.layout.keyboard_base(&self.geometry),
                ),
                || self.shadow_group(),
            ),
            self.lower(&look),
            self.props_group("propsScene", PropAnchor::Scene),
            self.keyboard.container(self.options),
            self.props_group("propsOnKeyboard", PropAnchor::OnKeyboard),
            self.upper(&look),
            self.fx(),
            self.props_group("propsForeground", PropAnchor::Foreground),
        ];
        let canvas = Node::group(ID("canvas"), kept.canvas.share(canvas));
        DisplayList {
            root: Node::group(ID("root"), kept.root.share(vec![canvas])),
        }
    }

    /// The parts only the look (palette and theme) decides, as last built for it.
    fn look(&self) -> Arc<LookParts> {
        self.kept
            .look
            .get((self.palette, self.theme), || Arc::new(self.look_parts()))
    }

    /// The shown props' parts at `anchor`, in a group named `id`.
    fn props_group(&self, id: &'static str, anchor: PropAnchor) -> Node {
        let nodes = self.props.nodes(anchor, self.options.on_screen);
        Node::group(ID(id), self.kept.props[anchor.index()].share(nodes))
    }

    /// Pop-up bubbles, then the Zzz (`fx`'s sublayers). Swift interleaves them in the order they
    /// were added; here every bubble comes before every Z. They don't overlap in practice: the Z's
    /// sit at y 15 to 45 and the bubbles above the keys. Core Animation animations, which
    /// `render(in:)` never shows: only on screen. With `core_animation` the Z's carry their
    /// animation and stay put; without it each frame poses them.
    fn fx(&self) -> Node {
        let mut nodes = Vec::new();
        if self.options.on_screen {
            nodes.extend(self.popups.nodes(self.options.text));
            if self.options.text {
                if self.options.core_animation {
                    nodes.extend(self.zzz.animated_nodes());
                } else {
                    nodes.extend(self.zzz.nodes());
                }
            }
        }
        Node::group(ID("fx"), self.kept.fx.share(nodes))
    }

    /// Grounding shadows under the keyboard: shapes that draw nothing and cast a shadow from
    /// their `shadowPath`. `render(in:)` casts only from what is drawn, so there they cast none.
    fn shadow_group(&self) -> Node {
        let base = self.layout.keyboard_base(&self.geometry);
        let contact = Rect::new(
            base.min_x() + 3.0,
            base.max_y() + 0.5,
            base.width() - 6.0,
            3.0,
        );
        let ambient = Rect::new(
            base.min_x() - 2.0,
            base.max_y() - 6.0,
            base.width() + 4.0,
            14.0,
        );
        let shadow = |id, rect, corner, opacity, radius| {
            Node::group(ID(id), vec![]).with_shadow(Shadow {
                color: black(),
                opacity,
                radius,
                offset: Vector::ZERO,
                path: if self.options.on_screen {
                    crate::path::rounded_rect(rect, corner, corner).map(Into::into)
                } else {
                    None
                },
            })
        };
        Node::group(
            ID("shadowGroup"),
            vec![
                shadow("ambientShadow", ambient, 7.0, 0.18, 6.0),
                shadow("contactShadow", contact, 1.5, 0.35, 1.5),
            ],
        )
        .as_static()
    }

    /// What only the look decides: the rim light's gradient and the strokes that mask it, the
    /// body's and the head's fur, patches, volume and features, the accessories.
    fn look_parts(&self) -> LookParts {
        let p = &self.palette;
        let s = &self.statics;
        // Rim light: one gradient masked by strokes of every silhouette part. The fills are drawn
        // on top, so only the outer half of each stroke, the true outer silhouette, stays visible.
        let rim_width = if self.theme.increase_contrast {
            4.0
        } else {
            2.6
        };
        let rim = |id: &'static str, path: &Option<Path>| {
            shape(ID(id), path, None, line(black(), rim_width))
        };
        let canvas = Rect::new(
            0.0,
            0.0,
            self.layout.canvas.width,
            self.layout.canvas.height,
        );
        let rim_fill = crate::path::rect(canvas).map(|fill| {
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
        });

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

        let ear = |outer: &'static str,
                   inner: &'static str,
                   paths: (&Option<Path>, &Option<Path>),
                   fill| {
            let mut ear = vec![];
            ear.extend(shape(ID(outer), paths.0, solid(fill), None));
            ear.extend(shape(ID(inner), paths.1, solid(p.ear_inner), None));
            ear
        };
        let ears = [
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
        ];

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

        let wrapped = |n: Option<Node>| n.map(|n| Shared::new(vec![n]));
        LookParts {
            rim_fill,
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
            body,
            accessories_neck: Node::group(ID("accessoriesNeck"), self.accessories.neck.clone()),
            ears,
            head,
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

    /// The rim light, the tail and the body: behind the keyboard, cut at its top edge while the
    /// cat ducks (the tail can still peek over it).
    fn lower(&self, look: &LookParts) -> Node {
        let p = &self.palette;
        let kept = &self.kept;
        let bt = transform(&self.body_transform());
        let ht = transform(&self.head_transform());
        let (ear_lt, ear_rt) = self.ear_transforms();
        let tail = self.tail_path().map(Shared::new);
        let rim_width = if self.theme.increase_contrast {
            4.0
        } else {
            2.6
        };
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

    fn cut_mask(&self, id: NodeId, cut: Rect) -> Mask {
        let path = crate::path::rect(cut).expect("a cut has area");
        Mask::Shapes(vec![Node::shape(id, path, solid(black()), None)].into())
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

    /// The head, the forelegs and what the paws hold: drawn over the keyboard, cut at its top
    /// edge while the cat ducks.
    fn upper(&self, look: &LookParts) -> Node {
        let pose = &self.pose;
        let mut children = Vec::with_capacity(4);
        children.push(self.head_group(look));
        children.push(self.arms_group());
        for (paw, id, anchor) in [
            (Paw::Left, "propsPawL", PropAnchor::LeftPaw),
            (Paw::Right, "propsPawR", PropAnchor::RightPaw),
        ] {
            let rest = if paw == Paw::Left {
                self.layout.rest_paw_l
            } else {
                self.layout.rest_paw_r
            };
            let d = pose.paw(paw).target - rest;
            children.push(
                self.props_group(id, anchor)
                    .with_transform(transform(&LayerKit::translation(d.x, d.y))),
            );
        }
        let upper = Node::group(ID("upper"), self.kept.upper.share(children));
        match self.cut {
            Some(cut) => upper.with_mask(self.cut_mask(ID("upperCut"), cut)),
            None => upper,
        }
    }

    fn head_group(&self, look: &LookParts) -> Node {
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
    fn content(open: f64, smile: f64) -> f64 {
        clamp((smile - 0.2) / 0.2, 0.0, 1.0) * clamp((0.8 - open) / 0.3, 0.0, 1.0)
    }

    /// The eyes, as last drawn while the pose's eyes, the palette and the night stay the same.
    fn eyes(&self) -> Nodes {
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
        let s = &self.statics;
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
            let n = |name| NodeId::indexed(name, i as u32);
            let glow_opacity = self.eye_glow_opacity();
            let (glow, iris, mask) = self.kept.eye_still[i].get((p.iris, glow_opacity), || {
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
            });
            let mut group = Vec::with_capacity(2);
            group.extend(glow);
            let pc = center + Point::new(pose.gaze.dx * 1.9, pose.gaze.dy * 1.3);
            let pupil = LayerKit::ellipse(
                pc,
                lerp(1.2, 4.9, pose.pupil) * lerp(0.5, 1.0, visible_open),
                5.4,
            );
            let g = Point::new(pose.gaze.dx * 0.4, pose.gaze.dy * 0.3);
            let glint = LayerKit::ellipse(center + Point::new(2.2, -2.8) + g, 1.3, 1.3);
            let glint2 = LayerKit::ellipse(center + Point::new(-1.6, 2.4) + g, 0.55, 0.55);
            let lids_key = (p.fur, p.lid_edge, visible_open, smile, pose.lid_tilt);
            let (lower_lid, lid, lid_edge) = self.kept.eye_lids[i].get(lids_key, || {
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

                // `lowerLid.isHidden = smile < 0.02`.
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
                let lid = shape_of(n("lid"), lid.path(), solid(p.fur), None)
                    .map(|l| l.with_transform(tilt));
                let lid_edge = shape_of(n("lidEdge"), edge.path(), None, line(p.lid_edge, 0.9))
                    .map(|e| {
                        e.with_transform(tilt).with_opacity(if visible_open > 0.95 {
                            0.45
                        } else {
                            1.0
                        })
                    });
                (lower_lid, lid, lid_edge)
            });

            let mut parts = Vec::with_capacity(7);
            parts.extend(iris);
            parts.extend(shape_of(n("pupil"), pupil.path(), solid(p.pupil), None));
            parts.extend(shape_of(n("glint"), glint.path(), solid(p.glint), None));
            parts.extend(
                shape_of(n("glint2"), glint2.path(), solid(p.glint), None)
                    .map(|g| g.with_opacity(0.6)),
            );
            parts.extend(lower_lid);
            parts.extend(lid);
            parts.extend(lid_edge);
            let mut content_group = Node::group(n("eyeContent"), parts);
            if let Some(mask) = mask {
                content_group = content_group.with_mask(mask);
            }
            group.push(content_group);
            out.push(
                Node::group(n("eye"), group)
                    .with_transform(transform(&LayerKit::scale(wide, wide, center)))
                    .with_opacity((1.0 - content) as f32),
            );
        }
        out
    }

    /// The mouth: a soft trapezoid when yawning, with tongue and two small fangs.
    fn mouth(&self) -> Mouth {
        let p = &self.palette;
        let pose = &self.pose;
        let mo = clamp(pose.mouth_open, 0.0, 1.0);
        // `mouthClosed.isHidden = mo > 0.06`.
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

    /// Forelegs: each a gradient (shoulder shade → fur) masked by leg + paw, plus a dark edge
    /// only along the lower side. In sublayer order under `render(in:)`; on screen ordered by
    /// depth so a nearer paw draws on top.
    fn arms_group(&self) -> Node {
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

/// The mouth's layers this frame (`None`: hidden).
struct Mouth {
    closed: bool,
    open: Option<Node>,
    tongue: Option<Node>,
    fangs: Option<Node>,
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
