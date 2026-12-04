//! Previews (`PreviewDriver`, `catav-ffi`'s `Preview`, moved): a feature's Settings scene on a
//! cat of its own, its clock moved on by the shell's, behind the same driver as a live cat.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::senses::stimulus::ActivityReport;
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_draw::renderer::RenderOptions;
use catav_draw::theme::CatTheme;
use catav_shell::driver::{CatDriver, Pointer, Source};
use catav_shell::preview::PreviewDriver;

const APP: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: false,
};

fn key(kind: KeyEventKind, code: KeyCode, chars: &str, at: f64) -> KeyEvent {
    KeyEvent {
        kind,
        code,
        is_repeat: false,
        characters: chars.to_string(),
        modifiers: ModifierSet::EMPTY,
        time: at,
    }
}

/// A preview: its scene moves on by the shell's time since the last step (at most 0.1 s), its
/// skip runs at `start`, and the live inputs are ignored.
#[test]
fn a_preview_takes_no_live_input() {
    let catalog = BehaviorCatalog::standard();
    let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
    assert!(
        PreviewDriver::new(
            "nope",
            "garland",
            Default::default(),
            geometry.clone(),
            catalog.clone()
        )
        .is_none()
    );
    assert!(
        PreviewDriver::new(
            "newYear",
            "nope",
            Default::default(),
            geometry.clone(),
            catalog.clone()
        )
        .is_none()
    );
    // Sleep's "Falls asleep" skips its first 12 s.
    let preview =
        PreviewDriver::new("sleep", "fallAsleep", Default::default(), geometry, catalog).unwrap();
    let mut d = CatDriver::new(Source::Preview(preview), CatTheme::INK, APP, None);
    assert!(d.set_width(240.0, 2.0));
    assert_eq!(d.session().now(), 0.0);
    d.start();
    let scene = d.session().now();
    assert!((scene - 12.0).abs() < 1e-6, "the skip ran: {scene}");
    assert_eq!(d.last_info().now, scene, "and was drawn");
    d.step(5.0, Pointer::At(Point::new(100.0, 50.0)));
    assert!(
        (d.session().now() - (scene + 0.1)).abs() < 1e-9,
        "one short step"
    );
    d.step(5.05, Pointer::Untracked);
    assert!((d.session().now() - (scene + 0.15)).abs() < 1e-9);
    d.step(4.0, Pointer::Untracked);
    assert!(
        (d.session().now() - (scene + 0.15)).abs() < 1e-9,
        "time never runs back"
    );

    let now = d.session().now();
    d.handle_key(key(KeyEventKind::Down, KeyCode::A, "a", 9.0), 9.0);
    assert!(!d.receive(
        &ActivityReport {
            since_any_input: 0.0,
            since_keyboard: 0.0
        },
        9.0
    ));
    assert!(!d.set_config(BrainConfig::new()));
    d.set_bedtime(true);
    d.set_grabbable(true);
    assert_eq!(d.session().now(), now);
    assert!(d.live().is_none());
    assert!(d.preview().is_some());
}

/// The person's options reach the scene's cat inside the sandbox; the scene carries on, by the
/// shell's time since the last step.
#[test]
fn options_reach_the_scene() {
    let catalog = BehaviorCatalog::standard();
    let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let mut p = PreviewDriver::new(
        "sleep",
        "fallAsleep",
        ModuleSettings::new(),
        geometry,
        catalog,
    )
    .unwrap();
    assert_eq!(PreviewDriver::MAX_STEP, 0.1);
    assert!(p.start().is_some());
    let before = p.player().session().now();
    let mut options = ModuleSettings::new();
    options.set_on(catav_core::behavior::module::ModuleID::SLEEP, true);
    p.set_options(options);
    p.step(0.05);
    assert!((p.player().session().now() - before - 0.05).abs() < 1e-9);
    // It plays to its end: drowsy, then asleep.
    let mut t = 0.05;
    while !p.is_done() && t < 30.0 {
        t += 1.0 / 30.0;
        p.step(t);
    }
    assert!(p.is_done(), "the scene showed what it shows");
}
