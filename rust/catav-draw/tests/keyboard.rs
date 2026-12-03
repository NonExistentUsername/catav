//! `CatKitTests/KeyboardLightingTests.swift`: a prop's drawing lights the keyboard (a backlight
//! and lit keys), a press shows over a lit key, the backlight glows the legends and the gaps, and
//! the legends repaint only on visible steps (1/16 of the backlight).
//!
//! Also: the key labels' opacity follows the view's width (parity masks every label).

mod support;

use catav_core::animation::layers::props_layer::PropPose;
use catav_core::animation::pose::Pose;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::props::{Prop, PropID, PropState};
use catav_core::geom::Rect;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_draw::color::RGBA;
use catav_draw::display_list::{Node, NodeId};
use catav_draw::render::cat_renderer::CatRenderer;
use catav_draw::render::prop_layers::{PropArt, PropArtRegistry, PropOutput};
use catav_draw::renderer::RenderOptions;
use catav_draw::scene::{KeyboardLighting, PropScene};
use catav_draw::theme::CatTheme;
use std::collections::BTreeMap;
use std::sync::Arc;

// Test-only prop that lights the keyboard: a backlight and the "1" key in gold.
const TEST_LIGHT: PropID = PropID::new("testLight");

fn gold() -> RGBA {
    RGBA::hex(0xF6D27A, 1.0)
}

struct LightProp;

impl Prop for LightProp {
    fn id(&self) -> PropID {
        TEST_LIGHT
    }

    fn state(&self, _facts: &BrainFacts, _t: f64) -> Option<f64> {
        None
    }
}

struct LightArt;

impl PropArt for LightArt {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        PropOutput {
            nodes: vec![],
            lighting: Some(KeyboardLighting::new(
                0.8 * pose.shown,
                BTreeMap::from([(KeyCode::ONE, gold())]),
            )),
            light: None,
        }
    }
}

fn renderer() -> CatRenderer {
    let mut art = PropArtRegistry::standard();
    art.register(TEST_LIGHT, Arc::new(|_: &PropScene| Box::new(LightArt)));
    CatRenderer::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        CatTheme::INK,
        CatLayout::standard(),
        &BehaviorCatalog::standard().adding_prop(LightProp),
        art,
    )
}

fn lit(r: &mut CatRenderer, on: bool) {
    let mut pose = Pose::sitting();
    pose.props = if on {
        vec![PropPose::new(TEST_LIGHT, 1.0, 1.0, 0.0)]
    } else {
        vec![]
    };
    r.apply(&pose);
}

#[test]
fn lighting_prop_lights_the_keyboard() {
    let mut r = renderer();
    assert!(r.keyboard_backlight() == 0.0 && r.lit_keys().is_empty());
    lit(&mut r, true);
    assert!((r.keyboard_backlight() - 0.8).abs() < 1e-6);
    assert_eq!(r.lit_keys(), &BTreeMap::from([(KeyCode::ONE, gold())]));
    assert_eq!(r.key_fill(KeyCode::ONE), Some(gold()));
    lit(&mut r, false);
    assert!(r.keyboard_backlight() == 0.0 && r.lit_keys().is_empty());
    assert_eq!(
        r.key_fill(KeyCode::ONE),
        Some(CatTheme::INK.palette().kb_key)
    );
}

#[test]
fn a_press_on_a_lit_key_shows_then_the_light_returns() {
    let mut r = renderer();
    lit(&mut r, true);
    r.set_key(KeyCode::ONE, true);
    assert_eq!(
        r.key_fill(KeyCode::ONE),
        Some(CatTheme::INK.palette().key_down)
    );
    r.set_key(KeyCode::ONE, false);
    assert_eq!(r.key_fill(KeyCode::ONE), Some(gold()));
}

/// Whether any key label in the list casts a shadow.
fn labels_cast_shadows(node: &Node) -> bool {
    match node {
        Node::Group {
            id,
            shadow,
            children,
            ..
        } => (id.0 == "keyLabel" && shadow.is_some()) || children.iter().any(labels_cast_shadows),
        _ => false,
    }
}

#[test]
fn backlight_glows_the_legends_and_the_gaps() {
    let mut r = renderer();
    let plain = r.legend_color(KeyCode::A);
    lit(&mut r, true);
    assert!(r.underglow_opacity() > 0.0);
    assert_ne!(r.legend_color(KeyCode::A), plain);
    // No offscreen shadow pass on screen: the underglow's shadow is its own path there. Under
    // `render(in:)`, which ignores shadow paths, it casts from what it draws.
    r.set_options(RenderOptions {
        on_screen: true,
        text: true,
        core_animation: false,
    });
    let underglow = |r: &CatRenderer| {
        let Some(Node::Group { shadow, .. }) =
            support::find(&r.display_list().root, NodeId::new("underglow"))
        else {
            panic!("no underglow group");
        };
        shadow.as_ref().map(|s| s.path.is_some())
    };
    assert_eq!(underglow(&r), Some(true));
    r.set_options(RenderOptions {
        on_screen: false,
        text: true,
        core_animation: false,
    });
    assert_eq!(underglow(&r), Some(false));
    // Legends glow by color, not by shadow.
    assert!(!labels_cast_shadows(&r.display_list().root));
    lit(&mut r, false);
    assert_eq!(r.underglow_opacity(), 0.0);
    assert_eq!(r.legend_color(KeyCode::A), plain);
}

#[test]
fn backlight_repaints_only_on_visible_steps() {
    let mut r = renderer();
    r.set_lighting(0.5, BTreeMap::new());
    let n = r.legend_repaints();
    r.set_lighting(0.505, BTreeMap::new());
    assert_eq!(r.legend_repaints(), n);
    r.set_lighting(0.7, BTreeMap::new());
    assert!(r.legend_repaints() > n);
}

/// The opacity of key `i`'s label (its group's).
fn label_opacity(r: &CatRenderer, i: u32) -> f32 {
    match support::find(&r.display_list().root, NodeId::indexed("keyLabel", i)) {
        Some(Node::Group { opacity, .. }) => *opacity,
        other => panic!("key {i}'s label: {other:?}"),
    }
}

/// `CatRenderer.layout`: key labels are hidden on a view narrower than 160 pt (specks at Small),
/// quiet (0.55) below 220 pt so the pop-up carries the letter, and full from 220 pt. A pressed
/// key shows its label at any width. Parity masks every label, so only this pins the bands.
#[test]
fn key_labels_fade_with_the_view_width() {
    let mut r = renderer();
    let keys = KeyboardGeometry::make(PhysicalLayout::Ansi).keys.len() as u32;
    assert!(keys > 60);
    for (width, expected) in [
        (100.0, 0.0),
        (140.0, 0.0),
        (159.9, 0.0),
        (160.0, 0.55),
        (180.0, 0.55),
        (219.9, 0.55),
        (220.0, 1.0),
        (240.0, 1.0),
        (320.0, 1.0),
    ] {
        r.layout(Rect::new(0.0, 0.0, width, width * 172.0 / 200.0), 2.0);
        for i in 0..keys {
            assert_eq!(label_opacity(&r, i), expected, "width {width}, key {i}");
        }
    }
    let a = KeyboardGeometry::make(PhysicalLayout::Ansi)
        .keys
        .iter()
        .position(|k| k.code == KeyCode::A)
        .unwrap() as u32;
    r.layout(Rect::new(0.0, 0.0, 140.0, 120.4), 2.0);
    r.set_key(KeyCode::A, true);
    assert_eq!(label_opacity(&r, a), 1.0);
    assert_eq!(label_opacity(&r, (a + 1) % keys), 0.0);
    r.set_key(KeyCode::A, false);
    assert_eq!(label_opacity(&r, a), 0.0);
}
