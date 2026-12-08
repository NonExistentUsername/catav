//! The cat, its keyboard and its props as a layer tree, kept as a display list.
//!
//! Visual language: planes are separated by value, not outlines. The body is a shade darker than
//! the head and forelegs, one directional rim light traces only the outer silhouette, and soft
//! gradients give volume.
//!
//! `apply` does what changes drawing state (ducking, the props' drawings, the keyboard's lighting,
//! night) and keeps the pose; the display list is built from that state the first time it is asked
//! for after a change ([`CatRenderer::display_list`]), which is the tree as it stands at that
//! moment. The tree, back to front:
//!
//! - `canvas`: `propsBackdrop`, `shadowGroup` (the ground shadows), `lower` (cut while ducking:
//!   rim light, tail, body), `propsScene`, the keyboard, `propsOnKeyboard`, `upper` (cut while
//!   ducking: head, forelegs, paw props), `fx` (pop-ups and the Zzz), `propsForeground`.
//!
//! In the reference raster (`RenderOptions::on_screen` false) shadows come from what is drawn, so
//! the ground shadows, which draw nothing, cast nothing, and the forelegs draw in sublayer order.
//! On screen the shadows use their paths and the forelegs sort by `zPosition`, as Core Animation
//! does.

mod body;
mod eyes;
mod face;
mod paws;
mod props;

use eyes::{EyeKey, EyeLids, EyeStill, LidsKey};

use crate::animations::{BubbleSpec, PopupTrack, ZzzTrack};
use crate::color::RGBA;
use crate::display_list::{DisplayList, Mask, Node, NodeId, Nodes, Paint, Shadow, Shared, Stroke};
use crate::fonts::NoText;
use crate::path::{MutablePath, Union};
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
use catav_core::geom::{Point, Rect, Vector};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::KeyboardGeometry;
use catav_core::layout::CatLayout;
use catav_core::math::{max, min};
use catav_core::modules::night_eyes::night_eyes_module::NightEyesModule;
use catav_core::session::Popup;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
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
    /// Points per canvas unit (`layout(bounds:scale:)`): the pop-up's font follows it.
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

    /// Drops every bubble and the text it holds (see [`crate::renderer::Renderer::clear_popups`]).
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

    /// Pop-up bubbles, then the Zzz (`fx`'s sublayers). Every bubble comes before every Z. They
    /// don't overlap in practice: the Z's sit at y 15 to 45 and the bubbles above the keys. Core
    /// Animation animations, which `render(in:)` never shows: only on screen. With `core_animation`
    /// the Z's carry their animation and stay put; without it each frame poses them.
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

    fn cut_mask(&self, id: NodeId, cut: Rect) -> Mask {
        let path = crate::path::rect(cut).expect("a cut has area");
        Mask::Shapes(vec![Node::shape(id, path, solid(black()), None)].into())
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
}
