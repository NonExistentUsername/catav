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
use catav_draw::display_list::{Node, Transform};
use catav_draw::raster::Damage;
use catav_draw::renderer::RenderOptions;
use catav_draw::theme::CatTheme;
use catav_shell::bounds::MAX_POINTER;
use catav_shell::driver::{CatDriver, FrameOut, Pointer, PurrEnded, Source, Viewport};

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
    let info = d.step(0.5, Pointer::Untracked).info;
    assert_eq!(info.now, 0.5);
    assert_eq!(d.session().now(), 0.5);
    assert_eq!(info.frame_rate, d.session().frame_rate());
    assert!(!info.purring);
    assert_eq!(d.step(f64::NAN, Pointer::Away).info, info);
    assert_eq!(d.step(2e9, Pointer::Away).info, info);
    assert_eq!(d.session().now(), 0.5);
    // A pointer beyond the bounds is sent as none; a fine one reaches the cat.
    let far = d
        .step(0.6, Pointer::At(Point::new(MAX_POINTER * 2.0, 0.0)))
        .info;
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
            purring = d.step(clock, p).info.purring;
        }
        i += 1;
    }
    assert!(purring, "no purr");
    assert!(d.last_info().purring);
    assert_eq!(d.set_paused(true), PurrEnded(true));
    assert!(d.is_paused());
    assert!(!d.last_info().purring, "the pause ended the purr");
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
    let info = d.step(0.1, Pointer::Untracked).info;
    assert_eq!(info.frame_rate, FrameRatePreference::CALM);
    assert_eq!(d.mode_name(), "idle");
}

/// A rasterizing shell's frames (Review Focus 4): the first is drawn whole, then only what
/// changed, within the window; a frame that draws as the last did is neither drawn nor
/// presented; a window moved to a display of another scale, or resized, is drawn whole at its
/// new size. (`catav-draw`'s `tests/damage.rs` holds the pixels drawn through the damage to a
/// full render's.)
#[test]
fn a_rasterizing_shell_gets_damage_skips_still_frames_and_redraws_a_new_scale_whole() {
    let catalog = BehaviorCatalog::standard();
    let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let session = CatSession::new(geometry, BrainConfig::new(), Some(42), catalog);
    let mut d = CatDriver::new(Source::Live(session), CatTheme::INK, APP, None);
    // Before a width, there are no pixels to tell damage in: everything.
    assert_eq!(d.viewport(), None);
    assert_eq!(
        d.step(0.05, Pointer::Untracked).out,
        FrameOut::Damage(Damage::Full)
    );

    assert!(d.set_width(240.0, 1.0));
    let v = d.viewport().unwrap();
    assert_eq!((v.width, v.height), (240, 206));
    assert_eq!(
        d.step(0.10, Pointer::Untracked).out,
        FrameOut::Damage(Damage::Full)
    );
    let within = |out: FrameOut, v: Viewport| match out {
        FrameOut::Damage(Damage::Rects(rects)) => rects
            .iter()
            .all(|r| r.x0 >= 0 && r.y0 >= 0 && r.x1 <= v.width as i32 && r.y1 <= v.height as i32),
        other => panic!("{other:?}"),
    };
    // The cat breathes: a part of the window.
    assert!(within(d.step(0.15, Pointer::Untracked).out, v));
    // The same time again: nothing moved.
    assert_eq!(d.step(0.15, Pointer::Untracked).out, FrameOut::Unchanged);
    assert_eq!(d.frame_out(), FrameOut::Unchanged);
    // A refused step draws nothing.
    assert_eq!(
        d.step(f64::NAN, Pointer::Untracked).out,
        FrameOut::Unchanged
    );

    // Moved to a 150 % display.
    assert!(d.set_width(240.0, 1.5));
    let v = d.viewport().unwrap();
    assert_eq!((v.width, v.height), (360, 309));
    assert_eq!(
        d.step(0.20, Pointer::Untracked).out,
        FrameOut::Damage(Damage::Full)
    );
    assert!(within(d.step(0.25, Pointer::Untracked).out, v));
    // Made smaller.
    assert!(d.set_width(140.0, 1.5));
    assert_eq!(
        d.step(0.30, Pointer::Untracked).out,
        FrameOut::Damage(Damage::Full)
    );
    // A refused width changes nothing.
    assert!(!d.set_width(f64::NAN, 1.5));
    assert!(matches!(
        d.step(0.35, Pointer::Untracked).out,
        FrameOut::Damage(Damage::Rects(_))
    ));
    // The window's buffer was made anew (or the window shown again): whole, then damage again.
    d.invalidate();
    assert_eq!(
        d.step(0.40, Pointer::Untracked).out,
        FrameOut::Damage(Damage::Full)
    );
    assert!(matches!(
        d.step(0.45, Pointer::Untracked).out,
        FrameOut::Damage(Damage::Rects(_))
    ));
}

/// The Mac's driver (Core Animation diffs the list into layer ops itself) tells no damage.
#[test]
fn a_core_animation_driver_tracks_no_damage() {
    let catalog = BehaviorCatalog::standard();
    let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let session = CatSession::new(geometry, BrainConfig::new(), Some(42), catalog);
    let mac = RenderOptions {
        core_animation: true,
        ..APP
    };
    let mut d = CatDriver::new(Source::Live(session), CatTheme::INK, mac, None);
    assert!(d.set_width(240.0, 2.0));
    for t in [0.05, 0.1, 0.1] {
        assert_eq!(
            d.step(t, Pointer::Untracked).out,
            FrameOut::Damage(Damage::Full)
        );
    }
}

/// The window's pixels at a width and scale: the canvas scaled to the width, bottom-aligned.
#[test]
fn viewports_size_the_window_and_place_the_canvas() {
    let v = Viewport::new(240.0, 1.25).unwrap();
    assert_eq!((v.width, v.height), (300, 258));
    assert_eq!(v.base, Transform::from_row(1.5, 0.0, 0.0, 1.5, 0.0, 0.0));
    // 206.4 rows: the 0.4 cut at the top.
    let v = Viewport::new(240.0, 1.0).unwrap();
    assert_eq!((v.width, v.height), (240, 206));
    assert_eq!(v.base.ty, -(206.4f64 - 206.0) as f32);
    assert_eq!(Viewport::new(0.5, 1.0), None);
    assert_eq!(Viewport::new(f64::NAN, 1.0), None);
    assert_eq!(Viewport::new(240.0, f64::INFINITY), None);
}
