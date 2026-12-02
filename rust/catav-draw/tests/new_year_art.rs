//! The drawing halves of `CatKitTests/NewYearTests.swift`: the garland follows the keyboard
//! (line 106), the holiday scarf stands in for a bow tie (line 133), and the countdown lights
//! 0, then 9 … 1 (line 201's `CountdownDrawing` half; its prop state half is in
//! `catav-core/tests/new_year.rs`).
//!
//! Also: the scarf keeps standing in for the theme's neck accessory until its prop is gone, as
//! it leaves too (Swift decides from the drawing's fixed `parts`, the renderer here from what
//! the art drew last).

use catav_core::animation::layers::props_layer::PropPose;
use catav_core::animation::pose::Pose;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::props::{PropID, PropState};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_draw::props::new_year::countdown::CountdownDrawing;
use catav_draw::props::new_year::garland::GarlandDrawing;
use catav_draw::render::cat_renderer::CatRenderer;
use catav_draw::render::prop_layers::{PropArt, PropArtRegistry};
use catav_draw::scene::{PropAnchor, PropScene};
use catav_draw::theme::{Accessory, CatTheme};

// Review Focus 4
#[test]
fn garland_follows_the_keyboard() {
    for layout in [
        PhysicalLayout::Ansi,
        PhysicalLayout::Iso,
        PhysicalLayout::Jis,
    ] {
        let scene = PropScene::new(&CatLayout::standard(), &KeyboardGeometry::make(layout));
        let d = GarlandDrawing::new(&scene);
        assert!(
            d.route_bounds()
                .contains_rect(&scene.keyboard.inset_by(2.5, 2.5)),
            "{layout:?}: {:?} around {:?}",
            d.route_bounds(),
            scene.keyboard
        );
        assert!(d.bulb_count() > 40, "{layout:?}: {}", d.bulb_count());
    }
}

fn bow_tie_renderer() -> CatRenderer {
    CatRenderer::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        CatTheme {
            accessory: Accessory::BowTie,
            ..CatTheme::INK
        },
        CatLayout::standard(),
        &BehaviorCatalog::standard(),
        PropArtRegistry::standard(),
    )
}

// Review Focus 5
#[test]
fn scarf_stands_in_for_a_bow_tie() {
    let mut r = bow_tie_renderer();
    let mut pose = Pose::sitting();
    pose.props = vec![PropPose::new(PropID::HOLIDAY_SCARF, 1.0, 1.0, 0.0)];
    r.apply(&pose);
    assert!(!r.theme_neck_shown());
    let anchors = r
        .prop_anchors(PropID::HOLIDAY_SCARF)
        .expect("the scarf is drawn");
    assert!(!anchors.is_empty() && anchors.iter().all(|a| *a == PropAnchor::Neck));
    pose.props = vec![];
    r.apply(&pose);
    assert!(r.theme_neck_shown());
}

/// While the scarf leaves (fading to nothing) its prop is still worn: the bow tie comes back
/// only once the prop is gone, as in Swift, where the neck part is the drawing's for good.
#[test]
fn scarf_keeps_the_bow_tie_hidden_while_it_leaves() {
    let mut r = bow_tie_renderer();
    let mut pose = Pose::sitting();
    for leaving in [0.0, 0.5, 1.0] {
        pose.props = vec![PropPose {
            leaving,
            ..PropPose::new(PropID::HOLIDAY_SCARF, 1.0, 1.0, 0.0)
        }];
        r.apply(&pose);
        assert!(!r.theme_neck_shown(), "leaving {leaving}");
    }
    pose.props = vec![];
    r.apply(&pose);
    assert!(r.theme_neck_shown());
}

#[test]
fn countdown_lights_zero_then_one() {
    let mut d = CountdownDrawing::new();
    let scene = PropScene::new(
        &CatLayout::standard(),
        &KeyboardGeometry::make(PhysicalLayout::Ansi),
    );
    let mut lit = |s: f64| -> Vec<KeyCode> {
        let pose = PropPose::new(PropID::COUNTDOWN, s, 1.0, 0.0);
        let state = PropState {
            id: pose.id,
            fill: pose.fill,
            variant: pose.variant,
        };
        d.draw(&state, &pose, &scene, &CatTheme::INK, pose.clock)
            .lighting
            .map(|l| l.keys.keys().copied().collect())
            .unwrap_or_default()
    };
    assert_eq!(lit(-10.0), vec![KeyCode::ZERO]);
    assert_eq!(lit(-9.5), vec![KeyCode::ZERO]);
    assert_eq!(lit(-9.0), vec![KeyCode::NINE]);
    assert_eq!(lit(-1.0), vec![KeyCode::ONE]);
    assert_eq!(lit(-0.01), vec![KeyCode::ONE]);
}
