//! `CatView`'s logic tests, on `CatSession` (`View/CatView.swift`'s non-drawing half):
//! `ReviewFixViewTests` (`ReviewFixTests.swift`), `theViewSendsBedtimeChangedOnlyOnAChange`
//! (`StimulusTests.swift`), and `liveSkipContinuesFromTheSkippedTime` (its manual-clock part) and
//! `hooksSeeEveryStep` (`PreviewTests.swift`). Swift's `renderer.activePopupCount` is
//! `popups().len()`, and `renderer.downKeys` is the last drawn frame's `pressed_keys`.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::strategies::FrameRatePreference;
use catav_core::cat::CatFrame;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::session::CatSession;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use support::{RecordingProjection, SeenStimuli};

fn ansi() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Ansi)
}

/// A manual view: `CatView(geometry: .make(.ansi), theme: .ink, config:, clock: .manual)`.
fn session(config: BrainConfig) -> CatSession {
    CatSession::new(ansi(), config, None, BehaviorCatalog::standard())
}

/// Swift's `KeyEvent(kind:code:characters:modifiers:time:)`.
fn key(kind: KeyEventKind, code: KeyCode, characters: &str, modifiers: ModifierSet) -> KeyEvent {
    let mut e = KeyEvent::new(kind, code, 0.0);
    e.characters = characters.to_string();
    e.modifiers = modifiers;
    e
}

/// The keys down after the last drawn frame (`renderer.downKeys.count`).
fn down_keys(frames: &[CatFrame]) -> usize {
    frames
        .last()
        .map(|f| f.pressed_keys.iter().collect::<BTreeSet<_>>().len())
        .unwrap_or(0)
}

// MARK: - ReviewFixViewTests

/// C2: keys typed while the cat is hidden/paused are never queued or shown later.
#[test]
fn paused_view_does_not_queue_or_pop_keys() {
    let mut v = session(BrainConfig::new());
    v.advance(0.3, 60.0);
    v.set_paused(true);
    for ch in "correcthorsebatterystaple".chars() {
        let Some(code) = DemoKeys::code(ch) else {
            continue;
        };
        v.handle(key(
            KeyEventKind::Down,
            code,
            &ch.to_string(),
            ModifierSet::EMPTY,
        ));
        v.handle(key(
            KeyEventKind::Up,
            code,
            &ch.to_string(),
            ModifierSet::EMPTY,
        ));
    }
    v.set_paused(false);
    let mut max_popups = 0;
    let mut max_down = 0;
    for _ in 0..12 {
        let frames = v.advance(1.0 / 60.0, 60.0);
        max_popups = max_popups.max(v.popups().len());
        max_down = max_down.max(down_keys(&frames));
    }
    assert_eq!(max_popups, 0);
    assert_eq!(max_down, 0);
}

#[test]
fn popups_off_keeps_no_typed_text() {
    let mut v = session(BrainConfig::new());
    v.show_popups = false;
    v.advance(0.3, 60.0);
    v.handle(key(KeyEventKind::Down, KeyCode::C, "c", ModifierSet::EMPTY));
    // Deliberately not Swift, which kept the text for 0.3 s whether or not pop-ups were on.
    assert!(v.popups().is_empty());
    assert!(!format!("{v:?}").contains("<redacted>"), "text was kept");
    // The paw still types: it lands, and nothing pops.
    let mut pressed = false;
    for _ in 0..60 {
        for f in v.advance(1.0 / 60.0, 60.0) {
            pressed |= f.pressed_keys.contains(&KeyCode::C);
        }
        assert!(v.popups().is_empty());
    }
    assert!(pressed, "the key still goes down");
}

#[test]
fn mirroring_paused_keeps_no_popup_text() {
    let mut c = BrainConfig::new();
    c.mirroring_paused = true;
    let mut v = session(c.clone());
    v.handle(key(KeyEventKind::Down, KeyCode::C, "c", ModifierSet::EMPTY));
    // Not in Swift, which can't see `popupText`: no text was kept at all.
    assert!(!format!("{v:?}").contains("<redacted>"));
    v.advance(0.5, 60.0);
    let mut c2 = c;
    c2.mirroring_paused = false;
    v.cat_mut().brain.set_config(c2);
    v.handle(key(
        KeyEventKind::Down,
        KeyCode::C,
        "c",
        ModifierSet::COMMAND,
    ));
    let mut max_popups = 0;
    for _ in 0..12 {
        v.advance(1.0 / 60.0, 60.0);
        max_popups = max_popups.max(v.popups().len());
    }
    assert_eq!(max_popups, 0); // ⌘C shows no stale "c"
}

// MARK: - StimulusTests

#[test]
fn the_view_sends_bedtime_changed_only_on_a_change() {
    let mut v = CatSession::new(
        ansi(),
        BrainConfig::new(),
        None,
        Arc::new(BehaviorCatalog::standard().adding_projection(RecordingProjection)),
    );
    for on in [false, false, true, true] {
        v.set_bedtime(on);
    }
    let names = v.cat().brain.facts().fact::<SeenStimuli>().names;
    assert_eq!(
        names
            .iter()
            .filter(|n| n.as_str() == "BedtimeChanged")
            .count(),
        1
    );
}

// MARK: - PreviewTests

/// Swift's live view runs `skip`'s seconds ahead of the display; on the manual clock the session's
/// time is the skipped time, and the next frames continue from there.
#[test]
fn live_skip_continues_from_the_skipped_time() {
    let mut v = session(BrainConfig::new());
    let t0 = v.now();
    v.skip(10.0);
    assert!((v.now() - (t0 + 10.0)).abs() < 0.5);
    v.advance(1.0, 30.0);
    assert!((v.now() - (t0 + 11.0)).abs() < 1e-6);
}

#[test]
fn hooks_see_every_step() {
    let mut v = session(BrainConfig::new());
    let before = Arc::new(AtomicUsize::new(0));
    let frames = Arc::new(AtomicUsize::new(0));
    let b = before.clone();
    v.before_step = Some(Arc::new(move |_, _| {
        b.fetch_add(1, Ordering::Relaxed);
    }));
    let f = frames.clone();
    v.on_frame = Some(Arc::new(move |_, _| {
        f.fetch_add(1, Ordering::Relaxed);
    }));
    v.advance(1.0, 30.0);
    v.skip(2.0);
    let before = before.load(Ordering::Relaxed);
    assert!(before.abs_diff(50) <= 1);
    assert_eq!(before, frames.load(Ordering::Relaxed));
}

// MARK: - New

/// Review Focus 4: a pop-up's text is gone once its lifetime ends, and `Debug` never shows it.
#[test]
fn popup_text_expires_and_is_redacted() {
    let mut v = session(BrainConfig::new());
    v.advance(0.3, 60.0);
    // The A key on a Russian layout.
    let e = key(KeyEventKind::Down, KeyCode::A, "ж", ModifierSet::EMPTY);
    let event_debug = format!("{e:?}");
    assert!(!event_debug.contains('ж'), "{event_debug}");
    assert!(event_debug.contains("<redacted>"), "{event_debug}");
    v.handle(e);
    let session_debug = format!("{v:?}"); // the text is waiting for the paw
    assert!(!session_debug.contains('ж'), "{session_debug}");
    assert!(session_debug.contains("<redacted>"), "{session_debug}");

    let mut shown = false;
    for _ in 0..60 {
        v.advance(1.0 / 60.0, 60.0);
        if !v.popups().is_empty() {
            shown = true;
            break;
        }
    }
    assert!(shown, "the paw landed on A and popped its text");
    assert_eq!(v.popups()[0].code, KeyCode::A);
    assert_eq!(v.popups()[0].text, "ж");
    let session_debug = format!("{v:?}");
    assert!(!session_debug.contains('ж'), "{session_debug}");
    assert!(session_debug.contains("<redacted>"), "{session_debug}");

    v.advance(1.0, 60.0); // past the pop-up's 0.77 s
    assert!(v.popups().is_empty());
    assert!(!format!("{v:?}").contains("<redacted>"), "no text is left");
}

/// A pop-up is on show for 0.77 s: still there just before, gone just after (`Popup::at` is when
/// it popped). `catav-draw`'s bubbles end with it.
#[test]
fn popup_lifetime_is_0_77_s() {
    let mut v = session(BrainConfig::new());
    v.advance(0.3, 60.0);
    v.handle(key(KeyEventKind::Down, KeyCode::A, "a", ModifierSet::EMPTY));
    let mut at = None;
    for _ in 0..60 {
        v.advance(1.0 / 60.0, 60.0);
        if let Some(p) = v.popups().first() {
            at = Some(p.at);
            break;
        }
    }
    let at = at.expect("the paw landed on A and popped it");
    v.step_to(at + 0.75);
    assert_eq!(v.popups().len(), 1, "on show at 0.75 s");
    assert_eq!(v.popups()[0].at, at);
    v.step_to(at + 0.78);
    assert!(v.popups().is_empty(), "gone at 0.78 s");
}

/// `skip` draws only its last step: a key the paw lands on mid-skip pops nothing, and the skip
/// returns the frame it draws.
#[test]
fn skip_draws_only_its_last_step() {
    let mut v = session(BrainConfig::new());
    v.advance(0.3, 60.0);
    v.handle(key(KeyEventKind::Down, KeyCode::J, "j", ModifierSet::EMPTY));
    assert!(v.skip(0.5).is_some());
    assert!(v.popups().is_empty());
    assert!(v.skip(0.0).is_none());
}

/// The pop-up goes over the key the cat has (`geometry.cap(for:)`): keypad 1 shows over 1.
#[test]
fn popups_go_over_the_canonical_key() {
    let mut v = session(BrainConfig::new());
    v.advance(0.3, 60.0);
    v.handle(key(
        KeyEventKind::Down,
        KeyCode::KEYPAD1,
        "1",
        ModifierSet::EMPTY,
    ));
    let mut codes: Vec<KeyCode> = vec![];
    for _ in 0..60 {
        v.advance(1.0 / 60.0, 60.0);
        codes.extend(v.popups().iter().map(|p| p.code));
    }
    assert!(!codes.is_empty());
    assert!(codes.iter().all(|&c| c == KeyCode::ONE), "{codes:?}");
}

/// The frame rate and the status text are the current mode's traits.
#[test]
fn frame_rate_and_status_text_follow_the_mode() {
    let mut v = session(BrainConfig::new());
    v.advance(0.3, 60.0);
    assert_eq!(v.cat().brain.mode(), Mode::IDLE);
    assert_eq!(v.frame_rate(), FrameRatePreference::CALM);
    assert_eq!(v.status_text(), "Keeping you company");
    v.handle(key(KeyEventKind::Down, KeyCode::J, "j", ModifierSet::EMPTY));
    v.advance(0.1, 60.0);
    assert_eq!(v.cat().brain.mode(), Mode::TYPING);
    assert_eq!(v.frame_rate(), FrameRatePreference::ACTIVE);
    assert_eq!(v.status_text(), "Typing with you");
}

// MARK: - The live clock (phase 3)

/// A live shell's clock: inputs between steps are stamped at the shell's time, not the last
/// step's. After `step_to(1.0)` and `set_now(1.4)` the session's time is 1.4, and a key handled
/// then is timed at 1.4. The observable is the brain's `BrainFacts::last_key_at`, the time the
/// keyboard projection gave the last key-down.
#[test]
fn inputs_are_stamped_at_set_now() {
    let mut v = session(BrainConfig::new());
    v.step_to(1.0);
    v.set_now(1.4);
    assert_eq!(v.now(), 1.4);
    v.handle(key(KeyEventKind::Down, KeyCode::J, "j", ModifierSet::EMPTY));
    assert_eq!(v.cat().brain.facts().last_key_at, 1.4);
}

/// Review Focus 5: `skip` of an infinite time returns nothing, at once (`+∞` used to loop for
/// ever). Run on a thread so a hang fails the test instead of stalling the run.
#[test]
fn skip_rejects_infinity() {
    for seconds in [f64::INFINITY, -f64::INFINITY] {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut v = session(BrainConfig::new());
            let _ = tx.send(v.skip(seconds).is_none());
        });
        let skipped_nothing = rx
            .recv_timeout(std::time::Duration::from_secs(2))
            .unwrap_or_else(|_| panic!("skip({seconds}) didn't return within 2 s"));
        assert!(skipped_nothing, "skip({seconds}) returned a frame");
    }
}
