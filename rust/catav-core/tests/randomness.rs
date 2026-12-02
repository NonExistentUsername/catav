//! `CatKitTests/RandomnessTests.swift`: the cat's random choices come from its seed, never from
//! its clock.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::senses::stimulus::{ActivityReport, KeyInput};
use catav_core::cat::Cat;
use catav_core::input::key_event::KeyEventKind;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::dozing::dozing_module::DozingModule;
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;

#[derive(Clone, PartialEq, Debug)]
struct Change {
    t: f64,
    mode: String,
    started: Option<&'static str>,
}

fn cat(config: BrainConfig, start: f64) -> Cat {
    Cat::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        config,
        42,
        start,
        BehaviorCatalog::standard(),
    )
}

/// `KeyInput(kind: kind, code: .a, typesText: true)`.
fn a_key(kind: KeyEventKind) -> KeyInput {
    let mut k = KeyInput::new(kind, KeyCode::A);
    k.types_text = true;
    k
}

/// Two hours away, then ten minutes of steady typing, on a cat whose clock starts at `start`.
fn run(start: f64) -> Vec<Change> {
    let mut config = BrainConfig::new();
    config.modules.set(DozingModule::AFTER, 120.0);
    let mut cat = cat(config, start);
    let mut out: Vec<Change> = vec![];
    let mut last_mode = String::new();
    let mut next_key = 7200.0;
    let mut t = 0.0;
    while t <= 7800.0 {
        while next_key <= t && next_key < 7800.0 {
            cat.receive(&a_key(KeyEventKind::Down), start + next_key);
            cat.receive(&a_key(KeyEventKind::Up), start + next_key + 0.07);
            cat.receive(
                &ActivityReport {
                    since_any_input: 0.0,
                    since_keyboard: 0.0,
                },
                start + next_key,
            );
            next_key += 0.25;
        }
        let frame = cat.step(0.5, start + t);
        let mode = frame.output.mode.to_string();
        if mode != last_mode || frame.output.started_activity.is_some() {
            out.push(Change {
                t,
                mode: mode.clone(),
                started: frame.output.started_activity.as_ref().map(|a| a.name),
            });
            last_mode = mode;
        }
        t += 0.5;
    }
    out
}

#[test]
fn same_seed_same_cat_whatever_the_clock() {
    let a = run(0.0);
    let b = run(100_000.0);
    assert!(a.iter().any(|c| c.mode == "routine"));
    assert!(a.iter().any(|c| c.mode == "dozingAtKeys"));
    assert_eq!(a, b);
}

/// A video and three minutes of snacking: the bites fall at the same moments whenever the clock
/// started.
#[test]
fn snacking_is_the_same_whatever_the_clock() {
    fn bites(start: f64) -> Vec<f64> {
        let mut config = BrainConfig::new();
        config.set_sleep_delay(900.0);
        let mut cat = cat(config, start);
        cat.receive(&VideoPlayingChanged { on: true }, start + 1.0);
        let mut out: Vec<f64> = vec![];
        let mut t = 0.0;
        while t <= 240.0 {
            let frame = cat.step(0.1, start + t);
            if frame.output.started_activity.is_some() {
                out.push((t * 10.0).round() / 10.0);
            }
            t += 0.1;
        }
        out
    }
    let a = bites(0.0);
    let b = bites(100_000.0);
    assert!(a.len() >= 4);
    assert_eq!(a, b);
}

#[test]
fn modules_draw_independently() {
    let alone = BrainFacts::random_with_seed(7, ModuleID::ROUTINES, 3, 0.0..=1.0);
    let _ = BrainFacts::random_with_seed(7, ModuleID::DOZING, 3, 0.0..=1.0);
    let after = BrainFacts::random_with_seed(7, ModuleID::ROUTINES, 3, 0.0..=1.0);
    let dozing = BrainFacts::random_with_seed(7, ModuleID::DOZING, 3, 0.0..=1.0);
    assert_eq!(alone, after);
    assert_ne!(alone, dozing);
    assert_ne!(
        BrainFacts::random_with_seed(7, ModuleID::ROUTINES, 4, 0.0..=1.0),
        alone
    );
    assert_ne!(
        BrainFacts::random_with_seed(8, ModuleID::ROUTINES, 3, 0.0..=1.0),
        alone
    );
}
