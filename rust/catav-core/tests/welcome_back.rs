//! `CatKitTests/WelcomeBackTests.swift`: `WelcomeBackTests` and `WelcomeBackReviewTests`.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, CatBrain};
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::senses::stimulus::{KeyInput, NapRequested, PointerMoved};
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::welcome_back::welcome_back_fact::MacSlept;
use support::test_cat::TestCat;

// MARK: - WelcomeBackTests: coming back after hours away gets a greeting, once; a short absence
// doesn't.

fn config(sleep: bool, sleep_delay: f64) -> BrainConfig {
    let mut c = BrainConfig::new();
    c.modules.set_on(ModuleID::SLEEP, sleep);
    c.modules.set_on(ModuleID::ROUTINES, false);
    c.set_sleep_delay(sleep_delay);
    c
}

fn cat(sleep: bool, sleep_delay: f64) -> TestCat {
    TestCat::with(
        BehaviorCatalog::standard(),
        config(sleep, sleep_delay),
        2.0,
        false,
    )
}

fn count(c: &TestCat, g: &Gesture) -> usize {
    c.frames()
        .iter()
        .filter(|f| f.output.gestures.contains(g))
        .count()
}

#[test]
fn greets_after_two_hours_away() {
    let mut c = cat(false, 900.0);
    c.press(KeyCode::A, 1.0);
    c.press(KeyCode::A, 7202.0);
    c.run(7206.0);
    assert_eq!(count(&c, &Gesture::welcome_back()), 1);
}

#[test]
fn no_greeting_after_one_hour_fifty_nine() {
    let mut c = cat(false, 900.0);
    c.press(KeyCode::A, 1.0);
    c.press(KeyCode::A, 7141.0);
    c.run(7146.0);
    assert_eq!(count(&c, &Gesture::welcome_back()), 0);
}

#[test]
fn greeting_replaces_the_wake_once() {
    // Review Focus 5
    let mut c = cat(true, 900.0);
    c.press(KeyCode::A, 1.0);
    c.press(KeyCode::A, 7300.0);
    c.run(7305.0);
    assert_eq!(count(&c, &Gesture::welcome_back()), 1);
    assert_eq!(count(&c, &Gesture::startle()), 0);
}

#[test]
fn a_short_nap_still_startles() {
    let mut c = cat(true, 30.0);
    c.press(KeyCode::A, 1.0);
    c.press(KeyCode::A, 200.0);
    c.run(204.0);
    assert_eq!(count(&c, &Gesture::startle()), 1);
    assert_eq!(count(&c, &Gesture::welcome_back()), 0);
}

// MARK: - WelcomeBackReviewTests: a Mac that slept, a cat that was hidden, a nap and a pointer.

fn brain(sleep: bool) -> CatBrain {
    CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        config(sleep, 900.0),
        1,
        0.0,
        BehaviorCatalog::standard(),
    )
}

/// `KeyInput(kind:code:typesText: true)`.
fn key_input(kind: KeyEventKind) -> KeyInput {
    KeyInput {
        kind,
        code: KeyCode::A,
        is_repeat: false,
        modifiers: ModifierSet::EMPTY,
        types_text: true,
    }
}

fn key(b: &mut CatBrain, t: f64) {
    b.receive(&key_input(KeyEventKind::Down), t);
    b.receive(&key_input(KeyEventKind::Up), t + 0.05);
}

fn greetings(b: &mut CatBrain, from: f64, to: f64) -> usize {
    let (mut n, mut t) = (0, from);
    while t <= to {
        if b.tick(t).gestures.contains(&Gesture::welcome_back()) {
            n += 1;
        }
        t += 0.1;
    }
    n
}

/// The brain's clock stops while the Mac sleeps: the app says how long it slept.
#[test]
fn a_slept_mac_counts_as_away() {
    let mut b = brain(false);
    let _ = b.tick(0.1);
    key(&mut b, 1.0);
    let _ = b.tick(1.2);
    b.receive(&MacSlept { duration: 7300.0 }, 5.0); // the lid closed overnight; brain time barely moved
    key(&mut b, 6.0);
    assert_eq!(greetings(&mut b, 6.1, 8.0), 1);
}

/// Hidden for two hours while the person kept typing (keys reach the brain, ticks don't): no return.
#[test]
fn typing_while_hidden_is_no_return() {
    let mut b = brain(false);
    let _ = b.tick(0.1);
    let mut t = 60.0;
    while t <= 7200.0 {
        key(&mut b, t);
        t += 60.0;
    }
    assert_eq!(greetings(&mut b, 7201.0, 7203.0), 0);
}

/// Nap Now, back after hours: the pointer first (the cat stays asleep), then a key wakes it — one
/// greeting.
#[test]
fn nap_now_then_pointer_greets_once() {
    let mut b = brain(true);
    let _ = b.tick(0.1);
    key(&mut b, 1.0);
    b.receive(&NapRequested, 2.0);
    let mut n = greetings(&mut b, 2.1, 30.0);
    let pointer = |x: f64| PointerMoved {
        point: Some(Point::new(x, 150.0)),
        over_cat: false,
    };
    b.receive(&pointer(40.0), 7300.0);
    b.receive(&pointer(60.0), 7300.2);
    n += greetings(&mut b, 7300.3, 7305.0);
    key(&mut b, 7305.5);
    n += greetings(&mut b, 7305.6, 7308.0);
    assert_eq!(n, 1);
}
