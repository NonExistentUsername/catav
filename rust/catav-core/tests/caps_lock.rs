//! `CatKitTests/CapsLockTests.swift`: the cat knows when Caps Lock is on, and its keyboard shows
//! it. `theSystemFlagMapsToCapsLock` (`EventTapLogic`, the Mac shell) is phase 3;
//! `theLightSitsOnTheCapsLockKey` (`CapsLockLight`'s drawing) is phase 2.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, CatBrain};
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::stimulus::{KeyInput, ModifiersReported};
use catav_core::input::key_event::{KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use support::test_cat::{Frame, TestCat};

fn brain() -> CatBrain {
    CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        BrainConfig::new(),
        1,
        0.0,
        BehaviorCatalog::standard(),
    )
}

#[test]
fn caps_lock_state_follows_the_keys() {
    let mut b = brain();
    let mut flags = KeyInput::new(
        KeyEventKind::FlagsChanged { is_down: true },
        KeyCode::CAPS_LOCK,
    );
    flags.modifiers = ModifierSet::CAPS_LOCK;
    b.receive(&flags, 1.0);
    assert!(b.facts().caps_lock);
    b.receive(&KeyInput::new(KeyEventKind::Down, KeyCode::A), 2.0);
    assert!(!b.facts().caps_lock);
}

#[test]
fn modifiers_reported_carry_caps_lock() {
    let mut b = brain();
    b.receive(
        &ModifiersReported {
            modifiers: ModifierSet::CAPS_LOCK,
        },
        1.0,
    );
    assert!(b.facts().caps_lock);
    b.receive(
        &ModifiersReported {
            modifiers: ModifierSet::EMPTY,
        },
        2.0,
    );
    assert!(!b.facts().caps_lock);
}

#[test]
fn caps_lock_light_shows_while_on() {
    let mut cat = TestCat::new();
    cat.send(
        ModifiersReported {
            modifiers: ModifierSet::CAPS_LOCK,
        },
        1.0,
    );
    cat.send(
        ModifiersReported {
            modifiers: ModifierSet::EMPTY,
        },
        3.0,
    );
    let frames = cat.run(4.0);
    let lit = |f: &Frame| {
        f.output
            .props
            .iter()
            .any(|p| p.id == PropID::CAPS_LOCK_LIGHT)
    };
    assert!(frames.iter().filter(|f| f.t < 0.95).all(|f| !lit(f)));
    assert!(frames.iter().filter(|f| f.t > 1.05 && f.t < 2.95).all(lit));
    assert!(frames.iter().filter(|f| f.t > 3.05).all(|f| !lit(f)));
}
