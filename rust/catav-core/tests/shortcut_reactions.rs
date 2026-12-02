//! `CatKitTests/ShortcutReactionsTests.swift`: reactions to shortcuts: the copy chip, the save
//! stamp, a held key's lean, Caps Lock shouting.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::module_settings::SettingKey;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::stimulus::{KeyInput, ModifiersReported};
use catav_core::input::key_event::{KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::modules::reactions::reactions_module::ReactionsModule;
use support::test_cat::{Frame, TestCat};

fn cat(change: impl FnOnce(&mut BrainConfig)) -> TestCat {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(900.0);
    change(&mut c);
    TestCat::with(BehaviorCatalog::standard(), c, 20.0, false)
}

/// `KeyInput(kind:code:isRepeat:modifiers:typesText:)`.
fn key(
    kind: KeyEventKind,
    code: KeyCode,
    is_repeat: bool,
    modifiers: ModifierSet,
    types_text: bool,
) -> KeyInput {
    KeyInput {
        kind,
        code,
        is_repeat,
        modifiers,
        types_text,
    }
}

fn chord(cat: &mut TestCat, code: KeyCode, t: f64) {
    let command = ModifierSet::COMMAND;
    cat.send(key(KeyEventKind::Down, code, false, command, false), t);
    cat.send(key(KeyEventKind::Up, code, false, command, false), t + 0.08);
}

fn times(cat: &TestCat, g: &Gesture) -> Vec<f64> {
    cat.frames()
        .iter()
        .filter(|f| f.output.gestures.contains(g))
        .map(|f| f.t)
        .collect()
}

fn chip_shown(f: &Frame) -> bool {
    f.output.props.iter().any(|p| p.id == PropID::COPY_CHIP)
}

fn caps_letter(kind: KeyEventKind) -> KeyInput {
    key(kind, KeyCode::H, false, ModifierSet::CAPS_LOCK, true)
}

#[test]
fn copy_then_paste_pats_the_chip() {
    let mut c = cat(|_| {});
    chord(&mut c, KeyCode::C, 1.0);
    chord(&mut c, KeyCode::V, 5.0);
    c.run(7.0);
    assert_eq!(times(&c, &Gesture::pick_up_chip()).len(), 1);
    assert_eq!(times(&c, &Gesture::pat_chip()).len(), 1);
    assert!(
        c.frames()
            .iter()
            .filter(|f| f.t > 1.3 && f.t < 4.9)
            .all(chip_shown)
    );
    assert!(
        c.frames()
            .iter()
            .filter(|f| f.t > 5.8)
            .all(|f| !chip_shown(f))
    );
}

#[test]
fn copy_spam_picks_up_once() {
    // Review Focus 1
    let mut c = cat(|_| {});
    for t in [1.0, 1.4, 1.8, 2.2] {
        chord(&mut c, KeyCode::C, t);
    }
    c.run(4.0);
    assert_eq!(times(&c, &Gesture::pick_up_chip()).len(), 1);
}

#[test]
fn a_stale_chip_is_not_patted() {
    // Review Focus 1
    let mut c = cat(|_| {});
    chord(&mut c, KeyCode::C, 1.0);
    chord(&mut c, KeyCode::V, 62.0);
    c.run(63.0);
    assert!(times(&c, &Gesture::pat_chip()).is_empty());
    assert_eq!(times(&c, &Gesture::small_pat()).len(), 1);
}

#[test]
fn save_stamps_at_most_every_ten_seconds() {
    let mut c = cat(|_| {});
    for t in [1.0, 3.0, 12.0] {
        chord(&mut c, KeyCode::S, t);
    }
    c.run(13.0);
    let stamps = times(&c, &Gesture::save_stamp());
    assert_eq!(stamps.len(), 2);
    assert!(stamps.first().is_some_and(|&t| t < 1.5));
    assert!(stamps.last().is_some_and(|&t| t > 11.9));
}

#[test]
fn a_held_key_leans_once_after_a_second() {
    let mut c = cat(|_| {});
    let hold = |c: &mut TestCat, t0: f64| {
        let none = ModifierSet::EMPTY;
        c.send(
            key(KeyEventKind::Down, KeyCode::DELETE, false, none, false),
            t0,
        );
        let mut t = t0 + 0.5;
        while t < t0 + 2.0 {
            c.send(
                key(KeyEventKind::Down, KeyCode::DELETE, true, none, false),
                t,
            );
            t += 0.1;
        }
        c.send(
            key(KeyEventKind::Up, KeyCode::DELETE, false, none, false),
            t0 + 2.0,
        );
    };
    hold(&mut c, 1.0);
    hold(&mut c, 100.0);
    c.run(103.0);
    let leans = times(&c, &Gesture::lean_on_key());
    assert_eq!(leans.len(), 1);
    // A second after the first repeat (1.5).
    assert!(leans.first().is_some_and(|&t| (2.45..=2.7).contains(&t)));
}

#[test]
fn caps_lock_typing_shouts_once_per_burst() {
    let mut c = cat(|_| {});
    c.send(
        ModifiersReported {
            modifiers: ModifierSet::CAPS_LOCK,
        },
        0.5,
    );
    let letters = |c: &mut TestCat, t0: f64, t1: f64| {
        let mut t = t0;
        while t <= t1 {
            c.send(caps_letter(KeyEventKind::Down), t);
            c.send(caps_letter(KeyEventKind::Up), t + 0.06);
            t += 0.2;
        }
    };
    letters(&mut c, 1.0, 3.0);
    letters(&mut c, 10.0, 10.4);
    c.run(11.0);
    assert_eq!(times(&c, &Gesture::caps_shout()).len(), 2);
}

type Script = Box<dyn Fn(&mut TestCat)>;

#[test]
fn each_option_silences_its_reaction() {
    let cases: Vec<(SettingKey<bool>, Gesture, Script)> = vec![
        (
            ReactionsModule::COPY_PASTE,
            Gesture::pick_up_chip(),
            Box::new(|c| chord(c, KeyCode::C, 1.0)),
        ),
        (
            ReactionsModule::SAVE,
            Gesture::save_stamp(),
            Box::new(|c| chord(c, KeyCode::S, 1.0)),
        ),
        (
            ReactionsModule::CAPS_LOCK,
            Gesture::caps_shout(),
            Box::new(|c| {
                c.send(
                    ModifiersReported {
                        modifiers: ModifierSet::CAPS_LOCK,
                    },
                    0.5,
                );
                c.send(caps_letter(KeyEventKind::Down), 1.0);
            }),
        ),
    ];
    for (option, gesture, script) in cases {
        let mut c = cat(|c| c.modules.set(option, false));
        script(&mut c);
        c.run(3.0);
        assert!(times(&c, &gesture).is_empty(), "{}", option.name);
    }
    let mut held = cat(|c| c.modules.set(ReactionsModule::HELD_KEY, false));
    let none = ModifierSet::EMPTY;
    held.send(
        key(KeyEventKind::Down, KeyCode::DELETE, false, none, false),
        1.0,
    );
    for i in 0..15 {
        held.send(
            key(KeyEventKind::Down, KeyCode::DELETE, true, none, false),
            1.5 + (i as f64) * 0.1,
        );
    }
    held.run(4.0);
    assert!(times(&held, &Gesture::lean_on_key()).is_empty());
}

#[test]
fn ten_copies_pick_up_once() {
    // Review Focus 1, as the review asked: ten over four seconds
    let mut c = cat(|_| {});
    for i in 0..10 {
        chord(&mut c, KeyCode::C, 1.0 + (i as f64) * 0.4);
    }
    c.run(6.0);
    assert_eq!(times(&c, &Gesture::pick_up_chip()).len(), 1);
}

#[test]
fn paste_spam_pats_once() {
    let mut c = cat(|_| {});
    for i in 0..10 {
        chord(&mut c, KeyCode::V, 1.0 + (i as f64) * 0.3);
    }
    c.run(5.0);
    assert_eq!(
        times(&c, &Gesture::small_pat()).len() + times(&c, &Gesture::pat_chip()).len(),
        1
    );
}

#[test]
fn no_chip_without_a_pickup() {
    let mut c = cat(|_| {});
    chord(&mut c, KeyCode::C, 1.0);
    chord(&mut c, KeyCode::V, 2.0);
    chord(&mut c, KeyCode::C, 3.0); // within 3 s of the pickup: no new pickup, so no chip either
    c.run(4.0);
    let picked: Vec<f64> = times(&c, &Gesture::pick_up_chip())
        .into_iter()
        .filter(|&t| t > 2.9)
        .collect();
    let chip = c
        .frames()
        .iter()
        .filter(|f| f.t > 3.3 && f.t < 4.0)
        .any(chip_shown);
    assert_eq!(chip, !picked.is_empty());
}
