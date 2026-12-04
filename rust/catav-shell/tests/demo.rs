//! Demo typing (`CatView.runDemo`, held by `MacShellTests/PreviewTests.swift`
//! `demoTypingPressesDemoKeys`): 0.8 s after the text is set, per character with a demo key a
//! key down and its key up 0.07 s later, 0.13–0.24 s apart, 0.2 s more over a character without
//! one, the text again 2.2 s after its pass; no text, no keys.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::input::key_event::KeyEventKind;
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::session::CatSession;
use catav_draw::renderer::RenderOptions;
use catav_draw::theme::CatTheme;
use catav_shell::demo::DemoTyper;
use catav_shell::driver::{CatDriver, Pointer, Source};

fn code(ch: char) -> KeyCode {
    DemoKeys::code(ch).unwrap()
}

#[test]
fn demo_typing_presses_demo_keys_on_catviews_timing() {
    let (j, space, k, ret) = (code('j'), code(' '), code('k'), code('\n'));
    let mut demo = DemoTyper::new(7);
    assert!(demo.due(0.0).is_empty());
    demo.set_text(Some("j k€\n"), 0.0);
    assert!(demo.due(0.79).is_empty());
    assert!(demo.queue().is_empty(), "nothing before 0.8 s");

    // The first key goes down at 0.8, stamped then; the rest wait their time.
    let pressed = demo.due(0.8);
    assert_eq!(pressed.len(), 1);
    assert_eq!(
        (pressed[0].kind, pressed[0].code, pressed[0].time),
        (KeyEventKind::Down, j, 0.8)
    );
    assert_eq!(pressed[0].characters, "j");
    let queue: Vec<_> = demo.queue().iter().cloned().collect();
    let codes: Vec<KeyCode> = queue.iter().map(|(_, e)| e.code).collect();
    assert_eq!(codes, [j, space, space, k, k, ret, ret]);
    let kinds: Vec<KeyEventKind> = queue.iter().map(|(_, e)| e.kind).collect();
    use KeyEventKind::{Down, Up};
    assert_eq!(kinds, [Up, Down, Up, Down, Up, Down, Up]);
    let chars: Vec<&str> = queue.iter().map(|(_, e)| e.characters.as_str()).collect();
    assert_eq!(chars, ["j", " ", " ", "k", "k", "\n", "\n"]);
    assert!(queue.iter().all(|(at, e)| *at == e.time));
    let at: Vec<f64> = queue.iter().map(|(at, _)| *at).collect();
    assert!((at[0] - 0.87).abs() < 1e-9);
    let gaps = [at[1] - 0.8, at[3] - at[1], at[5] - at[3]];
    assert!(
        (0.13..=0.24).contains(&gaps[0]) && (0.13..=0.24).contains(&gaps[1]),
        "{gaps:?}"
    );
    assert!((0.33..=0.44).contains(&gaps[2]), "€ adds 0.2 s: {gaps:?}");
    assert!((at[2] - at[1] - 0.07).abs() < 1e-9);

    // Each key is pressed at the step that reaches it, stamped at that step's time.
    let mut t: f64 = 0.8;
    let mut all = vec![];
    while !demo.queue().is_empty() && t < 3.0 {
        t += 1.0 / 60.0;
        for e in demo.due(t) {
            assert_eq!(e.time, t);
            all.push(e.code);
        }
    }
    assert_eq!(all, [j, space, space, k, k, ret, ret]);
    let last_down = at[5];

    // It loops, 2.2 s after the pass's end (the last key's down plus one more interval).
    let mut looped_at = None;
    while looped_at.is_none() && t < 6.0 {
        t += 1.0 / 60.0;
        if !demo.due(t).is_empty() {
            looped_at = Some(t);
        }
    }
    let looped_at = looped_at.expect("it loops");
    assert!(
        looped_at >= last_down + 0.13 + 2.2
            && looped_at < last_down + 0.24 + 2.2 + 1.0 / 60.0 + 1e-9,
        "looped at {looped_at}, last key {last_down}"
    );

    // No text: the queue goes, and nothing is typed.
    demo.set_text(None, t);
    assert!(demo.queue().is_empty());
    for _ in 0..150 {
        t += 1.0 / 30.0;
        assert!(demo.due(t).is_empty());
    }
}

/// Swift walks the text by `Character`: a CR LF, or a letter with a combining mark, is one
/// character of more than one scalar, which has no demo key (0.2 s, nothing pressed).
#[test]
fn a_character_of_several_scalars_has_no_demo_key() {
    let mut demo = DemoTyper::new(1);
    demo.set_text(Some("a\r\ne\u{301}b"), 0.0);
    let first = demo.due(0.8);
    assert_eq!(first[0].code, code('a'));
    let queue: Vec<_> = demo.queue().iter().cloned().collect();
    let codes: Vec<KeyCode> = queue.iter().map(|(_, e)| e.code).collect();
    assert_eq!(codes, [code('a'), code('b'), code('b')]);
    let gap = queue[1].0 - 0.8;
    assert!((0.53..=0.64).contains(&gap), "two 0.2 s gaps: {gap}");
}

/// A steady interval (the energy probe's 1/8 s), and the same seed types the same way.
#[test]
fn the_interval_can_be_set_and_seeds_repeat() {
    let mut a = DemoTyper::new(42);
    a.set_key_interval(0.125..=0.125);
    a.set_text(Some("ab"), 0.0);
    a.due(0.8);
    let at: Vec<f64> = a.queue().iter().map(|(at, _)| *at).collect();
    for (a, b) in at.iter().zip([0.87, 0.925, 0.995]) {
        assert!((a - b).abs() < 1e-12, "{at:?}");
    }
    assert_eq!(at.len(), 3);

    let times = |seed| {
        let mut d = DemoTyper::new(seed);
        d.set_text(Some("hello there"), 0.0);
        d.due(0.8);
        d.queue().iter().map(|(at, _)| *at).collect::<Vec<f64>>()
    };
    assert_eq!(times(3), times(3));
    assert_ne!(times(3), times(4));
}

/// Through the driver: each key goes to the cat with `ActivityReport(0, 0)`, and the cat types.
#[test]
fn demo_keys_make_the_cat_type() {
    let catalog = BehaviorCatalog::standard();
    let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let session = CatSession::new(geometry, BrainConfig::new(), Some(7), catalog);
    let options = RenderOptions {
        on_screen: true,
        text: true,
        core_animation: false,
    };
    let mut driver = CatDriver::new(Source::Live(session), CatTheme::INK, options, None);
    assert!(driver.set_width(240.0, 2.0));
    let mut demo = DemoTyper::new(7);
    driver.step(0.0, Pointer::Untracked);
    demo.set_text(Some("j k€\n"), 0.0);
    let mut t = 0.0;
    let mut typed = false;
    let mut pressed = 0;
    while t < 3.0 {
        t += 1.0 / 60.0;
        pressed += demo.press_due(t, &mut driver);
        driver.step(t, Pointer::Untracked);
        typed = typed || driver.mode_name() == "typing";
    }
    assert!(typed, "the cat didn't type");
    // "j k€\n": a down and an up for each of its four keys with a demo key, in the first pass.
    assert_eq!(
        pressed, 8,
        "press_due counts the keys it pressed, for the pacer"
    );
    assert_eq!(demo.press_due(t, &mut driver), 0);
}
