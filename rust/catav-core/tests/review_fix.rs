//! `CatKitTests/ReviewFixTests.swift`: regression tests for the final whole-branch review findings.
//! `pendingCommandsAreCapped` and `pendingGesturesAreCapped` read crate-private caps, so they live
//! beside `CatBrain` (`src/behavior/cat_brain.rs`'s tests).

use catav_core::animation::cat_animator::CatAnimator;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, BrainOutput, CatBrain, Gaze};
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::key_mirror::PawCommand;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::paw_planner::Paw;
use catav_core::behavior::senses::stimulus::{
    ActivityReport, KeyInput, ModifiersReported, NapRequested, PointerMoved,
};
use catav_core::geom::{Point, Rect, Size};
use catav_core::input::key_event::{KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_core::placement::Placement;
use std::collections::BTreeMap;

// MARK: - ReviewFixBrainTests

fn brain() -> CatBrain {
    CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        BrainConfig::new(),
        1,
        0.0,
        BehaviorCatalog::standard(),
    )
}

/// `KeyInput(kind:code:modifiers:)`.
fn with_modifiers(kind: KeyEventKind, code: KeyCode, modifiers: ModifierSet) -> KeyInput {
    let mut k = KeyInput::new(kind, code);
    k.modifiers = modifiers;
    k
}

/// `KeyInput(kind: .down, code: code, typesText: true)`.
fn typed(code: KeyCode) -> KeyInput {
    let mut k = KeyInput::new(KeyEventKind::Down, code);
    k.types_text = true;
    k
}

fn command_down() -> KeyInput {
    with_modifiers(
        KeyEventKind::FlagsChanged { is_down: true },
        KeyCode::COMMAND,
        ModifierSet::COMMAND,
    )
}

// I2: a modifier whose key-up was lost is released by the next event's real modifier state.
#[test]
fn lost_modifier_key_up_is_reconciled_on_next_key() {
    let mut b = brain();
    b.receive(&command_down(), 1.0);
    b.tick(1.01);
    b.receive(&typed(KeyCode::A), 5.0);
    let out = b.tick(5.01);
    assert!(out.paw_commands.contains(&PawCommand::Release {
        paw: Paw::Left,
        code: KeyCode::COMMAND
    }));
    assert!(out.paw_commands.iter().any(|c| matches!(
        c,
        PawCommand::Press {
            paw: Paw::Left,
            code: KeyCode::A,
            ..
        }
    )));
}

#[test]
fn reconcile_modifiers_releases_stale_holds() {
    let mut b = brain();
    b.receive(
        &with_modifiers(
            KeyEventKind::FlagsChanged { is_down: true },
            KeyCode::RIGHT_SHIFT,
            ModifierSet::SHIFT,
        ),
        1.0,
    );
    b.tick(1.01);
    b.receive(
        &ModifiersReported {
            modifiers: ModifierSet::EMPTY,
        },
        1.01,
    );
    assert!(b.tick(1.5).paw_commands.contains(&PawCommand::Release {
        paw: Paw::Right,
        code: KeyCode::RIGHT_SHIFT
    }));
}

#[test]
fn holds_released_when_falling_asleep() {
    let mut b = brain();
    b.receive(&command_down(), 1.0);
    let mut released = false;
    let mut t = 1.01;
    while t < 400.0 {
        if b.tick(t).paw_commands.contains(&PawCommand::Release {
            paw: Paw::Left,
            code: KeyCode::COMMAND,
        }) {
            released = true;
        }
        t += 0.5;
    }
    assert_eq!(b.mode(), Mode::ASLEEP);
    assert!(released);
}

// I3: Nap Now must survive the click that triggered it and ordinary mouse movement.
#[test]
fn nap_now_survives_triggering_click_and_mouse_moves() {
    let mut b = brain();
    b.tick(10.0);
    b.receive(&NapRequested, 10.02);
    assert_eq!(b.tick(10.033).mode, Mode::ASLEEP);
    b.receive(
        &ActivityReport {
            since_any_input: 0.49,
            since_keyboard: 900.0,
        },
        10.5,
    );
    assert_eq!(b.tick(10.6).mode, Mode::ASLEEP);
    b.receive(
        &PointerMoved {
            point: Some(Point::new(10.0, 10.0)),
            over_cat: false,
        },
        20.0,
    );
    b.receive(
        &PointerMoved {
            point: Some(Point::new(60.0, 30.0)),
            over_cat: false,
        },
        20.1,
    );
    b.receive(
        &ActivityReport {
            since_any_input: 0.0,
            since_keyboard: 900.0,
        },
        20.2,
    );
    assert_eq!(b.tick(20.3).mode, Mode::ASLEEP);
}

#[test]
fn nap_ends_on_key() {
    let mut b = brain();
    b.tick(10.0);
    b.receive(&NapRequested, 10.0);
    b.tick(11.0);
    b.receive(&typed(KeyCode::A), 30.0);
    let out = b.tick(30.05);
    assert_eq!(out.mode, Mode::TYPING);
    assert!(out.gestures.contains(&Gesture::startle()));
}

// MARK: - ReviewFixAnimatorTests

// I1: a held key with auto-repeat stays lit until it is released.
#[test]
fn held_key_with_repeats_stays_lit() {
    let g = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let mut a = CatAnimator::new(
        CatLayout::standard(),
        g.clone(),
        BehaviorCatalog::standard(),
    );
    let cap = g.cap(KeyCode::K).expect("a K key");
    let target = Point::new(cap.rect.mid_x(), cap.rect.min_y() + 0.12);
    let out = |cmds: Vec<PawCommand>| BrainOutput {
        mode: Mode::TYPING,
        started_activity: None,
        gestures: vec![],
        paw_commands: cmds,
        gaze: Gaze::None,
        in_zone: false,
        purring: false,
        decisions: vec![],
        props: vec![],
    };
    let press = || PawCommand::Press {
        paw: Paw::Right,
        target,
        hold: false,
        is_return: false,
        code: KeyCode::K,
    };
    let dt = 1.0 / 60.0;
    let mut t = 0.0;
    a.step(&out(vec![press()]), dt, t);
    let mut next_repeat = 0.5;
    let probes = [0.3, 0.6, 0.9, 1.15];
    let mut lit_at: [Option<bool>; 4] = [None; 4];
    while t < 1.2 {
        t += dt;
        let mut cmds: Vec<PawCommand> = vec![];
        if t >= next_repeat {
            cmds.push(press());
            next_repeat += 0.033;
        }
        a.step(&out(cmds), dt, t);
        for (i, probe) in probes.iter().enumerate() {
            if (t - probe).abs() < dt / 2.0 + 1e-9 {
                lit_at[i] = Some(a.pressed_keys().contains(&KeyCode::K));
            }
        }
    }
    assert_eq!(lit_at, [Some(true); 4]);
}

// MARK: - ReviewFixPlacementTests

fn cat_size() -> Size {
    Size::new(180.0, 155.0)
}

// I5: no displays attached must not crash and must not move the window.
#[test]
fn no_displays_gives_no_frame() {
    assert_eq!(
        Placement::target_frame(None, cat_size(), &BTreeMap::new(), None, None),
        None
    );
}

#[test]
fn default_uses_preferred_then_main_display() {
    let frames = BTreeMap::from([
        (1, Rect::new(0.0, 0.0, 1000.0, 800.0)),
        (2, Rect::new(1000.0, 0.0, 1000.0, 800.0)),
    ]);
    let f = Placement::target_frame(None, cat_size(), &frames, Some(1), Some(2))
        .expect("a frame on the preferred display");
    assert!(f.min_x() >= 1000.0);
    let g = Placement::target_frame(None, cat_size(), &frames, Some(1), Some(9))
        .expect("a frame on the main display");
    assert!(g.max_x() <= 1000.0);
}
