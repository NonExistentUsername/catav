//! The drawing halves of `CatKitTests/PropsTests.swift` (lines 164–262: a drawing sees its
//! keyboard, a neck part stands in for the theme's accessory, anchors draw at their depth, ear
//! parts turn with the ears, drawings get the theme, the popcorn bucket leaves as before, props
//! are drawn and hidden, parts sit at their anchors), `CapsLockTests.theLightSitsOnTheCapsLockKey`,
//! `NightTests.rendererDimsButEyesAndLitKeysStay`, `HeadphonesTests.theThemeAccessoryUsesTheSharedArt`
//! and `HeadphonesLookTests`.
//!
//! Swift reads a drawing's layers (`parts`, `superlayer`, `isHidden`, `convert(_:from:)`); here
//! the renderer's display list is read, each test part a node named for it. A test drawing's
//! state is shared with the test through the closure that makes it (Swift casts the drawing).
//!
//! Also: the Caps Lock light and the copy chip are drawn where and in the color Swift draws them
//! (parity masks the key labels above them at sizes ≥ 160), night dims the scene through the
//! `nightLight` prop, and every registered art survives odd clocks (Review Focus 5).

mod support;

use catav_core::animation::layers::props_layer::{PropPose, PropsLayer};
use catav_core::animation::pose::Pose;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::props::{Prop, PropID, PropState};
use catav_core::geom::{Point, Rect, Vector};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_draw::color::RGBA;
use catav_draw::display_list::{DisplayList, Node, NodeId, Paint};
use catav_draw::fonts::NoText;
use catav_draw::props::caps_lock_light::CapsLockLightDrawing;
use catav_draw::props::night_eyes::night_light::NightLightDrawing;
use catav_draw::props::popcorn::popcorn_bucket::PopcornBucketDrawing;
use catav_draw::raster::{self, Cache};
use catav_draw::render::cat_renderer::CatRenderer;
use catav_draw::render::headphones_art::HeadphonesArt;
use catav_draw::render::layer_kit::{LayerKit, transform};
use catav_draw::render::prop_layers::{PropArt, PropArtRegistry, PropOutput};
use catav_draw::renderer::RenderOptions;
use catav_draw::scene::{PropAnchor, PropScene};
use catav_draw::theme::{Accessory, CatPalette, CatTheme, EyeColor};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use tiny_skia::{Pixmap, Transform};

// MARK: - Test props (PropsTests.swift's), each drawn by a test art

const TEST_BOX: PropID = PropID::new("testBox");
const TEST_RIG: PropID = PropID::new("testRig");
const TEST_DEPTHS: PropID = PropID::new("testDepths");
const TEST_SCENE: PropID = PropID::new("testScene");
const TEST_NECK: PropID = PropID::new("testNeck");

/// A prop the brain never shows on its own: what is under test is how the renderer draws it.
struct TestProp(PropID);

impl Prop for TestProp {
    fn id(&self) -> PropID {
        self.0
    }

    fn state(&self, _facts: &BrainFacts, _t: f64) -> Option<f64> {
        None
    }
}

/// Parts at fixed anchors, each an empty group named `name`, indexed by its place in `anchors`
/// (Swift's bare `CALayer()` parts).
struct PartsArt {
    name: &'static str,
    anchors: Vec<PropAnchor>,
}

impl PropArt for PartsArt {
    fn draw(
        &mut self,
        _state: &PropState,
        _pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        PropOutput {
            nodes: self
                .anchors
                .iter()
                .enumerate()
                .map(|(i, a)| {
                    (
                        *a,
                        Node::group(NodeId::indexed(self.name, i as u32), vec![]),
                    )
                })
                .collect(),
            ..PropOutput::default()
        }
    }
}

/// `BoxDrawing`: one scene part, and the palette of every theme it was drawn in.
struct BoxArt {
    palettes: Arc<Mutex<Vec<CatPalette>>>,
}

impl PropArt for BoxArt {
    fn draw(
        &mut self,
        _state: &PropState,
        _pose: &PropPose,
        _scene: &PropScene,
        theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        self.palettes.lock().unwrap().push(theme.palette());
        PropOutput {
            nodes: vec![(
                PropAnchor::Scene,
                Node::group(NodeId::new("testBoxPart"), vec![]),
            )],
            ..PropOutput::default()
        }
    }
}

/// `SceneDrawing`'s record of what it was made from: the keyboard and the "1" key.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Seen {
    keyboard: Rect,
    one_key: Option<Rect>,
}

/// What the test arts tell the test.
#[derive(Clone, Default)]
struct Probes {
    palettes: Arc<Mutex<Vec<CatPalette>>>,
    /// Every scene drawing made, in order; drawing `n` draws its part as `testScenePart#n`.
    scenes: Arc<Mutex<Vec<Seen>>>,
}

fn box_catalog() -> BehaviorCatalog {
    BehaviorCatalog::standard()
        .adding_prop(TestProp(TEST_BOX))
        .adding_prop(TestProp(TEST_RIG))
        .adding_prop(TestProp(TEST_DEPTHS))
        .adding_prop(TestProp(TEST_SCENE))
        .adding_prop(TestProp(TEST_NECK))
}

fn box_art(probes: &Probes) -> PropArtRegistry {
    let mut art = PropArtRegistry::standard();
    let palettes = probes.palettes.clone();
    art.register(
        TEST_BOX,
        Arc::new(move |_: &PropScene| {
            Box::new(BoxArt {
                palettes: palettes.clone(),
            })
        }),
    );
    let parts = |name: &'static str, anchors: Vec<PropAnchor>| {
        Arc::new(move |_: &PropScene| {
            Box::new(PartsArt {
                name,
                anchors: anchors.clone(),
            }) as Box<dyn PropArt>
        })
    };
    art.register(
        TEST_RIG,
        parts(
            "testRigPart",
            vec![PropAnchor::Scene, PropAnchor::Head, PropAnchor::LeftPaw],
        ),
    );
    art.register(
        TEST_DEPTHS,
        parts(
            "testDepthsPart",
            vec![
                PropAnchor::Backdrop,
                PropAnchor::OnKeyboard,
                PropAnchor::Foreground,
                PropAnchor::LeftEar,
                PropAnchor::RightEar,
                PropAnchor::Scene,
                PropAnchor::Head,
            ],
        ),
    );
    art.register(TEST_NECK, parts("testNeckPart", vec![PropAnchor::Neck]));
    let scenes = probes.scenes.clone();
    art.register(
        TEST_SCENE,
        Arc::new(move |s: &PropScene| {
            let mut made = scenes.lock().unwrap();
            made.push(Seen {
                keyboard: s.keyboard,
                one_key: s.key_rect(KeyCode::ONE),
            });
            let n = made.len() - 1;
            Box::new(SceneArt(n as u32)) as Box<dyn PropArt>
        }),
    );
    art
}

/// `SceneDrawing`: one part on the keyboard, named for the drawing.
struct SceneArt(u32);

impl PropArt for SceneArt {
    fn draw(
        &mut self,
        _state: &PropState,
        _pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        PropOutput {
            nodes: vec![(
                PropAnchor::OnKeyboard,
                Node::group(NodeId::indexed("testScenePart", self.0), vec![]),
            )],
            ..PropOutput::default()
        }
    }
}

fn ansi() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Ansi)
}

/// `CatRenderer(geometry: .make(.ansi), theme:, catalog: boxCatalog())`.
fn box_renderer(theme: CatTheme, probes: &Probes) -> CatRenderer {
    CatRenderer::new(
        ansi(),
        theme,
        CatLayout::standard(),
        &box_catalog(),
        box_art(probes),
    )
}

/// `PropPose(id:fill:shown:drop:)`.
fn shown(id: PropID) -> PropPose {
    PropPose::new(id, 1.0, 1.0, 0.0)
}

/// The chain of nodes from the root down to the node named `id`, if it is drawn.
fn chain(list: &DisplayList, id: NodeId) -> Option<Vec<&Node>> {
    support::path_to(&list.root, id)
}

/// `rootLayer.convert(p, from: part)`: `p` in the coordinates of the node named `id` (its own
/// transform included), on the canvas. No layout: the root and the canvas are untransformed.
fn spot(list: &DisplayList, id: NodeId, p: Point) -> Point {
    let nodes = chain(list, id).unwrap_or_else(|| panic!("{id:?} isn't drawn"));
    let ts = nodes.iter().fold(Transform::identity(), |ts, n| match n {
        Node::Group { transform, .. } => ts.pre_concat(*transform),
        _ => ts,
    });
    let mut q = [tiny_skia::Point::from_xy(p.x as f32, p.y as f32)];
    ts.map_points(&mut q);
    Point::new(q[0].x as f64, q[0].y as f64)
}

/// Where the node named `id` sits among the canvas's direct children (its ancestor that is one).
fn depth(list: &DisplayList, id: NodeId) -> usize {
    let nodes = chain(list, id).unwrap_or_else(|| panic!("{id:?} isn't drawn"));
    let canvas = nodes
        .iter()
        .position(|n| n.id() == NodeId::new("canvas"))
        .expect("under the canvas");
    let top = nodes[canvas + 1].id();
    match nodes[canvas] {
        Node::Group { children, .. } => children.iter().position(|c| c.id() == top).unwrap(),
        _ => unreachable!(),
    }
}

fn canvas_children(list: &DisplayList) -> usize {
    match support::find(&list.root, NodeId::new("canvas")) {
        Some(Node::Group { children, .. }) => children.len(),
        _ => panic!("no canvas"),
    }
}

// MARK: - PropsTests

// Review Focus 1 (engine plan)
#[test]
fn drawings_see_the_keyboard() {
    let probes = Probes::default();
    let mut r = box_renderer(CatTheme::INK, &probes);
    let mut pose = Pose::sitting();
    pose.props = vec![shown(TEST_SCENE)];
    r.apply(&pose);
    let first = probes.scenes.lock().unwrap()[0];
    assert_eq!(first.keyboard, CatLayout::standard().keyboard_base(&ansi()));
    assert!(first.one_key.is_some());
    let iso = KeyboardGeometry::make(PhysicalLayout::Iso);
    r.set_geometry(iso.clone());
    r.apply(&pose);
    let made = probes.scenes.lock().unwrap().clone();
    // A new drawing, made for the new keyboard …
    assert_eq!(made.len(), 2);
    assert_eq!(made[1].keyboard, CatLayout::standard().keyboard_base(&iso));
    let list = r.display_list();
    assert!(chain(list, NodeId::indexed("testScenePart", 1)).is_some());
    // … and the first one's part is gone.
    assert!(chain(list, NodeId::indexed("testScenePart", 0)).is_none());
}

// Review Focus 2 (engine plan)
#[test]
fn neck_part_stands_in_for_the_theme_accessory() {
    let theme = CatTheme {
        accessory: Accessory::Scarf,
        ..CatTheme::INK
    };
    let mut r = box_renderer(theme, &Probes::default());
    assert!(r.theme_neck_shown());
    let mut pose = Pose::sitting();
    pose.props = vec![shown(TEST_NECK)];
    r.apply(&pose);
    assert!(!r.theme_neck_shown());
    // Drawn, in the body group.
    let drawn = chain(r.display_list(), NodeId::indexed("testNeckPart", 0)).expect("drawn");
    assert!(drawn.iter().any(|n| n.id() == NodeId::new("bodyGroup")));
    pose.props = vec![];
    r.apply(&pose);
    assert!(r.theme_neck_shown());
    // A theme change keeps the rule.
    r.set_theme(theme);
    assert!(r.theme_neck_shown());
}

/// `depthsRenderer(earL:)`: the depths prop drawn with the left ear at `ear_l`.
fn depths_renderer(ear_l: f64) -> CatRenderer {
    let mut r = box_renderer(CatTheme::INK, &Probes::default());
    let mut pose = Pose::sitting();
    pose.ear_l = ear_l;
    pose.props = vec![shown(TEST_DEPTHS)];
    r.apply(&pose);
    r
}

#[test]
fn anchors_draw_at_their_depth() {
    let r = depths_renderer(0.0);
    let list = r.display_list();
    // The depths art's parts, in `PartsArt` order.
    let at = |i: u32| depth(list, NodeId::indexed("testDepthsPart", i));
    let (backdrop, on_keyboard, foreground, left_ear, right_ear, scene, head) =
        (at(0), at(1), at(2), at(3), at(4), at(5), at(6));
    // Behind the body (the scene sits just above it).
    assert!(backdrop < scene);
    // Above the keyboard …
    assert!(scene < on_keyboard);
    // … below the head and arms.
    assert!(on_keyboard < head);
    assert_eq!(foreground, canvas_children(list) - 1);
    assert!(left_ear == head && right_ear == head);
}

// Review Focus 3 (Christmas plan)
#[test]
fn ear_parts_rotate_with_the_ears() {
    let spots = |ear_l: f64| {
        let r = depths_renderer(ear_l);
        let list = r.display_list();
        let p = Point::new(72.0, 23.0);
        (
            spot(list, NodeId::indexed("testDepthsPart", 3), p),
            spot(list, NodeId::indexed("testDepthsPart", 6), p),
        )
    };
    let (still, flicked) = (spots(0.0), spots(0.6));
    assert!((flicked.0.x - still.0.x).hypot(flicked.0.y - still.0.y) > 1.0);
    assert!((flicked.1.x - still.1.x).hypot(flicked.1.y - still.1.y) < 0.01);
}

/// Review Focus 3. Swift's renderer rethemes every drawing as `setTheme` runs; here an art gets
/// the theme with each draw (the plan's `draw(.., theme, ..)`), so the new theme reaches it at
/// the next `apply`.
#[test]
fn renderer_rethemes_prop_drawings() {
    let probes = Probes::default();
    let mut r = box_renderer(CatTheme::INK, &probes);
    let mut pose = Pose::sitting();
    pose.props = vec![shown(TEST_BOX)];
    r.apply(&pose);
    assert_eq!(probes.palettes.lock().unwrap().len(), 1);
    let green = CatTheme {
        eyes: EyeColor::Green,
        ..CatTheme::default()
    };
    r.set_theme(green);
    r.apply(&pose);
    let palettes = probes.palettes.lock().unwrap();
    assert_eq!(palettes.len(), 2);
    assert_eq!(palettes.last().unwrap().iris, green.palette().iris);
}

#[test]
fn bucket_leaves_as_before() {
    let layout = CatLayout::standard();
    let scene = PropScene::new(&layout, &ansi());
    let mut d = PopcornBucketDrawing::new(&layout);
    let pose = PropPose {
        leaving: 0.5,
        ..PropPose::new(PropID::POPCORN_BUCKET, 1.0, 1.0, 0.0)
    };
    let state = PropState::new(PropID::POPCORN_BUCKET, 1.0);
    let out = d.draw(&state, &pose, &scene, &CatTheme::INK, 0.0);
    let expected = LayerKit::scale(1.0, 1.0, PopcornBucketDrawing::ANCHOR).concatenating(
        &LayerKit::translation(0.0, PropsLayer::SLIDE_DISTANCE * 0.25),
    );
    let bucket = out
        .nodes
        .iter()
        .find(|(a, _)| *a == PropAnchor::Scene)
        .map(|(_, n)| n)
        .expect("the bucket");
    match bucket {
        Node::Group { transform: t, .. } => assert_eq!(*t, transform(&expected)),
        _ => panic!("the bucket is a group"),
    }
}

#[test]
fn renderer_draws_and_hides_props() {
    let mut r = box_renderer(CatTheme::INK, &Probes::default());
    let mut pose = Pose::sitting();
    pose.props = vec![shown(TEST_BOX)];
    r.apply(&pose);
    let part = NodeId::new("testBoxPart");
    assert!(chain(r.display_list(), part).is_some());
    pose.props = vec![];
    r.apply(&pose);
    assert!(chain(r.display_list(), part).is_none());
    // Hidden, not dropped.
    assert!(r.has_prop_drawing(TEST_BOX));
}

/// Scene parts stay put, head parts follow the head, paw parts ride the paw.
#[test]
fn renderer_places_parts_at_their_anchors() {
    let mut r = box_renderer(CatTheme::INK, &Probes::default());
    let mut pose = Pose::sitting();
    pose.props = vec![shown(TEST_RIG)];
    r.apply(&pose);
    let p = Point::new(100.0, 100.0);
    let parts = |r: &CatRenderer| {
        let list = r.display_list();
        let at = |i: u32| spot(list, NodeId::indexed("testRigPart", i), p);
        (at(0), at(1), at(2))
    };
    let moved = |a: Point, b: Point, d: Vector| {
        (b.x - a.x - d.dx).abs() < 1e-4 && (b.y - a.y - d.dy).abs() < 1e-4
    };
    let (scene, head, paw) = parts(&r);
    assert!(moved(scene, p, Vector::ZERO));

    pose.paw_l.target = pose.paw_l.target + Point::new(10.0, -5.0);
    r.apply(&pose);
    let now = parts(&r);
    assert!(moved(paw, now.2, Vector::new(10.0, -5.0)));
    assert!(moved(head, now.1, Vector::ZERO));
    assert!(moved(scene, now.0, Vector::ZERO));

    pose.head_offset = Vector::new(3.0, 2.0);
    r.apply(&pose);
    let now = parts(&r);
    assert!(moved(head, now.1, Vector::new(3.0, 2.0)));
    assert!(moved(scene, now.0, Vector::ZERO));
}

// MARK: - CapsLockTests, NightTests, HeadphonesTests

#[test]
fn the_light_sits_on_the_caps_lock_key() {
    for layout in [
        PhysicalLayout::Ansi,
        PhysicalLayout::Iso,
        PhysicalLayout::Jis,
    ] {
        let scene = PropScene::new(&CatLayout::standard(), &KeyboardGeometry::make(layout));
        let mut drawing = CapsLockLightDrawing::new(&scene);
        let pose = shown(PropID::CAPS_LOCK_LIGHT);
        let state = PropState::new(PropID::CAPS_LOCK_LIGHT, 1.0);
        let out = drawing.draw(&state, &pose, &scene, &CatTheme::INK, 0.0);
        let key = scene.key_rect(KeyCode::CAPS_LOCK).unwrap();
        let dot = path_of(&out, NodeId::new("capsLockLight"))
            .expect("the dot")
            .bounds();
        let mid = Point::new(
            ((dot.left() + dot.right()) / 2.0) as f64,
            ((dot.top() + dot.bottom()) / 2.0) as f64,
        );
        assert!(key.contains(mid), "{layout:?}");
    }
}

#[test]
fn renderer_dims_but_eyes_and_lit_keys_stay() {
    let mut r = CatRenderer::new(
        ansi(),
        CatTheme::INK,
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        PropArtRegistry::standard(),
    );
    let gold = RGBA::hex(0xFFE7A3, 1.0);
    r.set_lighting(0.0, BTreeMap::from([(KeyCode::ONE, gold)]));
    let (cap_before, lit_before) = (r.key_fill(KeyCode::A), r.key_fill(KeyCode::ONE));
    r.set_night(0.55);
    assert_ne!(r.key_fill(KeyCode::A), cap_before);
    assert_eq!(r.key_fill(KeyCode::ONE), lit_before);
    assert!((r.eye_glow_opacity() - 1.0).abs() < 0.01);
    assert!((r.night_amount() - 0.55).abs() < 0.02);
}

#[test]
fn the_theme_accessory_uses_the_shared_art() {
    assert_eq!(
        HeadphonesArt::layers(&CatTheme::default().palette()).len(),
        6
    );
}

/// The headphones prop's part, drawn for a cat in `theme`.
fn worn_drawing(theme: CatTheme) -> Node {
    let mut r = CatRenderer::new(
        ansi(),
        theme,
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        PropArtRegistry::standard(),
    );
    let mut pose = Pose::sitting();
    pose.props = vec![shown(PropID::HEADPHONES)];
    r.apply(&pose);
    support::find(&r.display_list().root, NodeId::new("headphones"))
        .expect("the headphones' part")
        .clone()
}

/// Final review: with a scarf, the headphones were drawn in the scarf's red.
#[test]
fn headphones_use_the_headphones_look() {
    let part = worn_drawing(CatTheme {
        accessory: Accessory::Scarf,
        ..CatTheme::default()
    });
    let Node::Group { children, .. } = part else {
        panic!("the part is a group");
    };
    let look = CatTheme {
        accessory: Accessory::Headphones,
        ..CatTheme::default()
    }
    .palette();
    match children.first() {
        Some(Node::Shape {
            stroke: Some(s), ..
        }) => assert_eq!(s.color, look.accessory_accent),
        other => panic!("the band first: {other:?}"),
    }
}

/// Final review: a theme that already wears headphones got a second pair popping in and a ghost
/// pair leaving.
#[test]
fn no_second_pair_when_the_theme_wears_headphones() {
    let part = worn_drawing(CatTheme {
        accessory: Accessory::Headphones,
        ..CatTheme::default()
    });
    let Node::Group { children, .. } = part else {
        panic!("the part is a group");
    };
    assert!(children.is_empty());
}

// MARK: - Night through its prop

/// `NightLightDrawing`: the scene dims by the night's amount, faded with the prop.
#[test]
fn night_light_dims_the_scene() {
    let scene = PropScene::new(&CatLayout::standard(), &ansi());
    let mut d = NightLightDrawing::new();
    let state = PropState::new(PropID::NIGHT_LIGHT, 1.0);
    let out = d.draw(
        &state,
        &shown(PropID::NIGHT_LIGHT),
        &scene,
        &CatTheme::INK,
        0.0,
    );
    assert!(out.nodes.is_empty());
    assert_eq!(out.light.map(|l| l.night), Some(0.55));
    let half = PropPose {
        leaving: 0.5,
        ..PropPose::new(PropID::NIGHT_LIGHT, 0.5, 1.0, 0.0)
    };
    let out = d.draw(&state, &half, &scene, &CatTheme::INK, 0.0);
    assert_eq!(out.light.map(|l| l.night), Some(0.55 * 0.5 * 0.5));
    // Through the renderer: dimmed in 1/32 steps, the eyes glowing.
    let mut r = CatRenderer::new(
        ansi(),
        CatTheme::INK,
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        PropArtRegistry::standard(),
    );
    let mut pose = Pose::sitting();
    pose.props = vec![shown(PropID::NIGHT_LIGHT)];
    r.apply(&pose);
    assert_eq!(r.night_amount(), 18.0 / 32.0);
    assert_eq!(r.eye_glow_opacity(), 1.0);
}

// MARK: - Under the key labels: the Caps Lock light and the copy chip

/// The path of the first shape named `id` in an art's output.
fn path_of(out: &PropOutput, id: NodeId) -> Option<tiny_skia::Path> {
    out.nodes
        .iter()
        .find_map(|(_, n)| match support::find(n, id)? {
            Node::Shape { path, .. } => Some((**path).clone()),
            Node::Group { children, .. } => children.iter().find_map(|c| match c {
                Node::Shape { path, .. } => Some((**path).clone()),
                _ => None,
            }),
            Node::Text(_) => None,
        })
}

/// The first shape under the node named `id` in the renderer's list: its fill, and its path's
/// center through every transform from the canvas down.
fn drawn_shape(r: &CatRenderer, id: NodeId) -> (Option<Paint>, Point) {
    let list = r.display_list();
    let nodes = chain(list, id).unwrap_or_else(|| panic!("{id:?} isn't drawn"));
    let mut ts = nodes.iter().fold(Transform::identity(), |ts, n| match n {
        Node::Group { transform, .. } => ts.pre_concat(*transform),
        _ => ts,
    });
    let mut node = *nodes.last().unwrap();
    while let Node::Group {
        children,
        transform,
        ..
    } = node
    {
        if !std::ptr::eq(node, *nodes.last().unwrap()) {
            ts = ts.pre_concat(*transform);
        }
        node = children.first().expect("a shape under it");
    }
    let Node::Shape { path, fill, .. } = node else {
        panic!("{id:?} draws no shape");
    };
    let b = path.bounds();
    let mut c = [tiny_skia::Point::from_xy(
        (b.left() + b.right()) / 2.0,
        (b.top() + b.bottom()) / 2.0,
    )];
    ts.map_points(&mut c);
    (fill.clone(), Point::new(c[0].x as f64, c[0].y as f64))
}

/// Whether the renderer's picture at `size` pt (scale 2, catsnap's bottom-aligned canvas) shows
/// `c`, opaque and within `tol` levels per channel, at or right beside canvas point `p` (a dot
/// 2.2 px wide may straddle pixels).
fn shows(r: &CatRenderer, size: f64, p: Point, c: RGBA, tol: i32) -> bool {
    let k = size / 200.0;
    let (w, h) = (size * 2.0, size * 172.0 / 200.0 * 2.0);
    let frac = h - h.floor();
    let mut image = Pixmap::new(w as u32, h as u32).unwrap();
    let base = Transform::from_row(
        (2.0 * k) as f32,
        0.0,
        0.0,
        (2.0 * k) as f32,
        0.0,
        -frac as f32,
    );
    raster::render(
        r.display_list(),
        &mut image,
        base,
        &NoText,
        &mut Cache::new(),
    );
    let (x, y) = ((p.x * 2.0 * k) as i64, (p.y * 2.0 * k - frac) as i64);
    let want = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32);
    (-1..=1).any(|dy| {
        (-1..=1).any(|dx| {
            let i = ((y + dy) * image.width() as i64 + x + dx) as usize * 4;
            let px = &image.data()[i..i + 4];
            px[3] == 255 && (0..3).all(|j| (px[j] as i32 - want[j]).abs() <= tol)
        })
    })
}

fn small_renderer(theme: CatTheme) -> CatRenderer {
    let mut r = CatRenderer::new(
        ansi(),
        theme,
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        PropArtRegistry::standard(),
    );
    r.layout(Rect::new(0.0, 0.0, 140.0, 120.4), 2.0);
    r.set_options(RenderOptions {
        on_screen: false,
        text: false,
        core_animation: false,
    });
    r
}

/// The green dot on Caps Lock is drawn, on its key and in its color, at Small (where no label
/// covers it) and at Large.
#[test]
fn caps_lock_light_is_drawn_on_its_key() {
    let mut r = small_renderer(CatTheme::INK);
    let mut pose = Pose::sitting();
    pose.props = vec![shown(PropID::CAPS_LOCK_LIGHT)];
    r.apply(&pose);
    let green = RGBA::hex(0x3BE36B, 1.0);
    let (fill, at) = drawn_shape(&r, NodeId::new("capsLockLight"));
    assert_eq!(fill, Some(Paint::Solid(green)));
    let key = r.key_frame(KeyCode::CAPS_LOCK).expect("a Caps Lock key");
    assert!(key.contains(at), "{at:?} on {key:?}");
    let cap = PropScene::new(&CatLayout::standard(), &ansi())
        .key_rect(KeyCode::CAPS_LOCK)
        .unwrap();
    let want = Point::new(cap.min_x() + 3.0, cap.min_y() + 3.0);
    assert!((at.x - want.x).abs() < 1e-4 && (at.y - want.y).abs() < 1e-4);
    for size in [140.0, 240.0] {
        assert!(shows(&r, size, at, green, 24), "{size} pt");
    }
    // Under `render(in:)` its glow comes from what it draws; on screen from its path.
    for (on_screen, with_path) in [(false, false), (true, true)] {
        r.set_options(RenderOptions {
            on_screen,
            text: false,
            core_animation: false,
        });
        assert_eq!(
            shadow_path(&r, NodeId::new("capsLockLight")),
            Some(with_path)
        );
    }
}

/// The copied chip is drawn above the left paw, in the eye color, at Small and at Large.
#[test]
fn copy_chip_is_drawn_above_the_left_paw() {
    let theme = CatTheme {
        eyes: EyeColor::Blue,
        ..CatTheme::INK
    };
    let mut r = small_renderer(theme);
    let mut pose = Pose::sitting();
    pose.props = vec![shown(PropID::COPY_CHIP)];
    r.apply(&pose);
    let iris = theme.palette().iris;
    let (fill, at) = drawn_shape(&r, NodeId::new("copyChip"));
    assert_eq!(fill, Some(Paint::Solid(iris)));
    let paw = CatLayout::standard().rest_paw_l;
    let want = Point::new(paw.x, paw.y - 5.2);
    assert!(
        (at.x - want.x).abs() < 1e-4 && (at.y - want.y).abs() < 1e-4,
        "{at:?}"
    );
    for size in [140.0, 240.0] {
        assert!(shows(&r, size, at, iris, 24), "{size} pt");
    }
    // It rides the paw.
    pose.paw_l.target = pose.paw_l.target + Point::new(4.0, -3.0);
    r.apply(&pose);
    let (_, moved) = drawn_shape(&r, NodeId::new("copyChip"));
    assert!((moved.x - at.x - 4.0).abs() < 1e-4 && (moved.y - at.y + 3.0).abs() < 1e-4);
    for (on_screen, with_path) in [(false, false), (true, true)] {
        r.set_options(RenderOptions {
            on_screen,
            text: false,
            core_animation: false,
        });
        assert_eq!(shadow_path(&r, NodeId::new("copyChip")), Some(with_path));
    }
}

/// The shadow of the group named `id`: `Some(has a path)`, `None` when it has no shadow.
fn shadow_path(r: &CatRenderer, id: NodeId) -> Option<bool> {
    match support::find(&r.display_list().root, id) {
        Some(Node::Group { shadow, .. }) => shadow.as_ref().map(|s| s.path.is_some()),
        _ => None,
    }
}

// MARK: - Review Focus 5

/// Every registered art draws at a clock just before the start and after days asleep, over the
/// fills its prop reports (fractions, the routines' seconds, the countdown's), shown, leaving
/// and held, on each keyboard, and its nodes rasterize: no panic, no endless loop.
#[test]
fn prop_art_survives_odd_clocks() {
    let art = PropArtRegistry::standard();
    let ids = art.ids();
    assert!(ids.len() >= 20, "{ids:?}");
    let layout = CatLayout::standard();
    for physical in [PhysicalLayout::Ansi, PhysicalLayout::Jis] {
        let scene = PropScene::new(&layout, &KeyboardGeometry::make(physical));
        for &id in &ids {
            let mut d = art.make(id, &scene).expect("registered");
            for clock in [-1.0, 1e7, -1.0] {
                for fill in [0.0, 0.5, 1.0, -10.0, 3.0, 10.4, 21.0] {
                    for (shown, leaving, holding) in
                        [(1.0, 0.0, false), (0.4, 0.0, true), (1.0, 0.6, false)]
                    {
                        let pose = PropPose {
                            leaving,
                            holding,
                            clock,
                            ..PropPose::new(id, fill, shown, 0.0)
                        };
                        let state = PropState::new(id, fill);
                        let out = d.draw(&state, &pose, &scene, &CatTheme::INK, clock);
                        if fill == 0.5 && !holding {
                            let mut image = Pixmap::new(140, 120).unwrap();
                            let nodes = out.nodes.into_iter().map(|(_, n)| n).collect();
                            raster::render(
                                &support::canvas(nodes),
                                &mut image,
                                Transform::from_scale(0.7, 0.7),
                                &NoText,
                                &mut Cache::new(),
                            );
                        }
                    }
                }
            }
        }
    }
}
