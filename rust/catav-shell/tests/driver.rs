//! The live driver (`CatDriver`): a session (or preview) stepped on the shell's clock and drawn
//! once per step, as `catav_step` and `CatView.step` do; the pause rule, both geometry owners,
//! and the input bounds.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::strategies::FrameRatePreference;
use catav_core::behavior::senses::stimulus::SecureInputChanged;
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::session::CatSession;
use catav_draw::display_list::Node;
use catav_draw::renderer::RenderOptions;
use catav_draw::theme::CatTheme;
use catav_shell::bounds::MAX_POINTER;
use catav_shell::driver::{CatDriver, Pointer, PurrEnded, Source};

const APP: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: false,
};

fn live(seed: u64) -> CatDriver {
    let catalog = BehaviorCatalog::standard();
    let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let session = CatSession::new(geometry, BrainConfig::new(), Some(seed), catalog);
    let mut d = CatDriver::new(Source::Live(session), CatTheme::INK, APP, None);
    assert!(d.set_width(240.0, 2.0));
    d
}

/// Every text run's text under `node`.
fn texts(node: &Node) -> Vec<String> {
    match node {
        Node::Group { children, .. } => children.into_iter().flat_map(texts).collect(),
        Node::Shape { .. } => vec![],
        Node::Text(run) => vec![run.text.clone()],
    }
}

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

/// A step: the clock, the pointer, one session step, the drawing; the frame info carries the
/// mode's rate, the purr and the time. A refused time steps nothing and returns the last info.
#[test]
fn steps_draw_and_report_the_frame() {
    let mut d = live(42);
    assert_eq!(d.last_info().now, 0.0);
    assert!(!texts(&d.display_list().root).is_empty(), "the key labels");
    let info = d.step(0.5, Pointer::Untracked);
    assert_eq!(info.now, 0.5);
    assert_eq!(d.session().now(), 0.5);
    assert_eq!(info.frame_rate, d.session().frame_rate());
    assert!(!info.purring);
    assert_eq!(d.step(f64::NAN, Pointer::Away), info);
    assert_eq!(d.step(2e9, Pointer::Away), info);
    assert_eq!(d.session().now(), 0.5);
    // A pointer beyond the bounds is sent as none; a fine one reaches the cat.
    let far = d.step(0.6, Pointer::At(Point::new(MAX_POINTER * 2.0, 0.0)));
    assert_eq!(far.now, 0.6);
    d.step(0.7, Pointer::At(Point::new(100.0, 50.0)));
    assert_eq!(d.last_info().now, 0.7);
}

/// Stroking the head makes the cat purr; pausing ends the purr once (no frame comes to end
/// it), and drops the pop-ups; resuming reports nothing.
#[test]
fn pausing_ends_the_purr_once_and_drops_popups() {
    let mut d = live(42);
    let mut clock = 0.0;
    let mut purring = false;
    let mut i = 0;
    while clock < 6.0 && !purring {
        let x = if i % 2 == 0 { 86.0 } else { 114.0 };
        let mut point = Some(Point::new(x, 52.0));
        for _ in 0..4 {
            clock += 1.0 / 30.0;
            let p = point.take().map_or(Pointer::Untracked, Pointer::At);
            purring = d.step(clock, p).purring;
        }
        i += 1;
    }
    assert!(purring, "no purr");
    assert_eq!(d.set_paused(true), PurrEnded(true));
    assert!(d.is_paused());
    assert_eq!(d.set_paused(true), PurrEnded(false), "once");
    assert_eq!(d.set_paused(false), PurrEnded(false));
    assert_eq!(
        d.set_paused(true),
        PurrEnded(false),
        "no frame said purring since"
    );

    // A key while paused only counts as activity: nothing pops up after resuming.
    let mut d = live(42);
    for i in 0..=15 {
        d.step(f64::from(i) / 30.0, Pointer::Untracked);
    }
    d.handle_key(key(KeyEventKind::Down, KeyCode::J, "j", 0.5), 0.5);
    let mut t = 0.5;
    let mut popped = false;
    for _ in 0..60 {
        t += 1.0 / 60.0;
        d.step(t, Pointer::Untracked);
        popped = popped || texts(&d.display_list().root).iter().any(|t| t == "j");
        if popped {
            break;
        }
    }
    assert!(popped, "no pop-up for the key");
    let _ = d.set_paused(true);
    assert!(d.session().popups().is_empty());
    assert!(!texts(&d.display_list().root).iter().any(|t| t == "j"));
}

/// The keyboard changes on both owners (the session's cat and the renderer); the width is
/// refused unless positive, finite and within bounds, and so is the scale.
#[test]
fn geometry_and_width() {
    let mut d = live(1);
    d.set_physical_layout(PhysicalLayout::Iso);
    assert_eq!(d.session().cat().geometry().layout, PhysicalLayout::Iso);
    assert_eq!(d.renderer().geometry().layout, PhysicalLayout::Iso);
    assert!(d.set_width(140.0, 1.25));
    for (pt, scale) in [
        (0.0, 2.0),
        (-1.0, 2.0),
        (f64::NAN, 2.0),
        (2e6, 2.0),
        (200.0, 0.0),
        (200.0, f64::INFINITY),
        (200.0, 100.0),
    ] {
        assert!(!d.set_width(pt, scale), "{pt} @ {scale}");
    }
    assert_eq!(d.options(), APP);
}

/// Keys and stimuli reach a live cat at the given time, and a bad time is refused.
#[test]
fn keys_and_stimuli_reach_the_live_cat() {
    let mut d = live(3);
    d.step(0.1, Pointer::Untracked);
    d.handle_key(key(KeyEventKind::Down, KeyCode::A, "a", 0.2), 0.2);
    assert_eq!(d.session().now(), 0.2);
    d.handle_key(key(KeyEventKind::Up, KeyCode::A, "a", f64::NAN), f64::NAN);
    assert_eq!(d.session().now(), 0.2);
    assert!(d.receive(&SecureInputChanged { on: true }, 0.3));
    assert!(!d.receive(&SecureInputChanged { on: false }, f64::INFINITY));
    assert_eq!(d.session().now(), 0.3);
    let mut config = BrainConfig::new();
    config.mirroring_paused = true;
    assert!(d.set_config(config.clone()));
    assert!(d.session().cat().brain.config().mirroring_paused);
}

/// `advance`: steps of 1/fps, each drawn; refused unless both are positive and finite and it is
/// at most 10 000 steps.
#[test]
fn advance_steps_and_draws() {
    let mut d = live(42);
    d.advance(0.6, 30.0);
    assert!((d.session().now() - 0.6).abs() < 1e-9);
    assert!((d.last_info().now - 0.6).abs() < 1e-9);
    for (s, fps) in [
        (0.0, 30.0),
        (1.0, 0.0),
        (f64::NAN, 30.0),
        (1.0, f64::INFINITY),
        (400.0, 30.0),
    ] {
        d.advance(s, fps);
        assert!((d.session().now() - 0.6).abs() < 1e-9, "{s} @ {fps}");
    }
}

/// The frame info's rate is the mode's: the resting cat is calm.
#[test]
fn the_resting_cat_is_calm() {
    let mut d = live(42);
    let info = d.step(0.1, Pointer::Untracked);
    assert_eq!(info.frame_rate, FrameRatePreference::CALM);
    assert_eq!(d.mode_name(), "idle");
}
