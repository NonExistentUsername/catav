//! The drawing half of `CatKitTests/BacklightTests.swift` (lines 39, 57, 82): the keyboard's
//! backlight eases to a new level (half-life 0.3 s), settles exactly at its target, and fades
//! with the prop's pop-in and leave. The prop's logic is tested in
//! `catav-core/tests/backlight.rs`.

use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::{PropID, PropState};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_draw::props::keyboard_backlight::keyboard_backlight_prop::KeyboardBacklightDrawing;
use catav_draw::render::prop_layers::PropArt;
use catav_draw::scene::PropScene;
use catav_draw::theme::CatTheme;

/// `d.apply(PropPose(id: .keyboardBacklight, fill:, shown:, drop: 0, leaving:, clock:))`, then
/// `d.lighting?.backlight`.
fn apply(
    d: &mut KeyboardBacklightDrawing,
    fill: f64,
    shown: f64,
    leaving: f64,
    clock: f64,
) -> Option<f64> {
    let scene = PropScene::new(
        &CatLayout::standard(),
        &KeyboardGeometry::make(PhysicalLayout::Ansi),
    );
    let pose = PropPose {
        leaving,
        clock,
        ..PropPose::new(PropID::KEYBOARD_BACKLIGHT, fill, shown, 0.0)
    };
    let state = PropState::new(PropID::KEYBOARD_BACKLIGHT, fill);
    let out = d.draw(&state, &pose, &scene, &CatTheme::INK, clock);
    assert!(out.nodes.is_empty(), "no layers");
    out.lighting.map(|l| l.backlight)
}

#[test]
fn lighting_follows_the_level_smoothly() {
    let mut d = KeyboardBacklightDrawing::new();
    let mut at = |clock: f64, fill: f64| apply(&mut d, fill, 1.0, 0.0, clock).unwrap_or(-1.0);
    for k in 0..=30 {
        at(k as f64 * 0.1, 0.2);
    }
    assert!((at(3.0, 0.2) - KeyboardBacklightModule::shown(0.2)).abs() < 0.01);
    let mid = at(3.1, 1.0);
    at(3.2, 1.0);
    let later = at(3.3, 1.0);
    assert!(mid > KeyboardBacklightModule::shown(0.2));
    // A once-a-second reading fades over most of that second, not in a step.
    assert!(later < 0.8);
    let mut v = 0.0;
    for k in 2..=20 {
        v = at(3.0 + k as f64 * 0.1, 1.0);
    }
    assert!(v > 0.98);
}

/// Energy: no near-zero glow left drawing for minutes.
#[test]
fn lighting_settles_at_zero() {
    let mut d = KeyboardBacklightDrawing::new();
    apply(&mut d, 0.6, 1.0, 0.0, 0.0);
    let mut last = None;
    for k in 1..=60 {
        last = apply(&mut d, 0.0001, 1.0, 0.0, k as f64 * 0.1);
    }
    assert_eq!(last, Some(KeyboardBacklightModule::shown(0.0001)));
}

#[test]
fn lighting_fades_with_the_props_pop_in_and_leave() {
    let mut d = KeyboardBacklightDrawing::new();
    let first = apply(&mut d, 1.0, 0.5, 0.0, 0.0);
    assert!((first.unwrap_or(0.0) - 0.5).abs() < 0.01);
    let gone = apply(&mut d, 1.0, 1.0, 1.0, 0.1);
    assert!(gone.unwrap_or(1.0) < 0.01);
}
