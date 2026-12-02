//! `CatKitTests/PawPlannerTests.swift`.

use catav_core::behavior::paw_planner::{Paw, PawPlanner};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};

fn planner() -> PawPlanner {
    PawPlanner::new(KeyboardGeometry::make(PhysicalLayout::Ansi))
}

#[test]
fn left_half_key_uses_left_paw() {
    let mut p = planner();
    assert_eq!(p.key_down(KeyCode::Q).map(|a| a.paw), Some(Paw::Left));
}

#[test]
fn right_half_key_uses_right_paw() {
    let mut p = planner();
    assert_eq!(p.key_down(KeyCode::P).map(|a| a.paw), Some(Paw::Right));
}

#[test]
fn target_is_near_top_center_of_key() {
    let mut p = planner();
    let cap = KeyboardGeometry::make(PhysicalLayout::Ansi)
        .cap(KeyCode::Q)
        .expect("Q");
    let a = p.key_down(KeyCode::Q).expect("an assignment");
    assert!((a.target.x - cap.rect.mid_x()).abs() < 0.001);
    assert!((a.target.y - (cap.rect.min_y() - 0.07)).abs() < 0.001);
}

#[test]
fn shortcut_uses_both_paws() {
    let mut p = planner();
    let cmd = p.key_down(KeyCode::COMMAND);
    assert_eq!(cmd.map(|a| a.paw), Some(Paw::Left));
    assert_eq!(cmd.map(|a| a.hold), Some(true));
    let c = p.key_down(KeyCode::C);
    assert_eq!(c.map(|a| a.paw), Some(Paw::Right));
    assert_eq!(c.map(|a| a.hold), Some(false));
}

#[test]
fn modifier_release_frees_paw() {
    let mut p = planner();
    p.key_down(KeyCode::COMMAND);
    assert_eq!(p.key_up(KeyCode::COMMAND), Some(Paw::Left));
    assert!(p.held().is_empty());
    assert_eq!(p.key_down(KeyCode::C).map(|a| a.paw), Some(Paw::Left));
}

#[test]
fn right_modifier_uses_right_paw() {
    let mut p = planner();
    assert_eq!(
        p.key_down(KeyCode::RIGHT_SHIFT).map(|a| a.paw),
        Some(Paw::Right)
    );
    let pa = p.key_down(KeyCode::P);
    assert_eq!(pa.map(|a| a.paw), Some(Paw::Left)); // right paw is holding shift
}

#[test]
fn space_alternates_paws() {
    let mut p = planner();
    p.key_down(KeyCode::A); // left
    assert_eq!(p.key_down(KeyCode::SPACE).map(|a| a.paw), Some(Paw::Right));
    p.key_down(KeyCode::L); // right
    assert_eq!(p.key_down(KeyCode::SPACE).map(|a| a.paw), Some(Paw::Left));
}

#[test]
fn return_is_marked() {
    let mut p = planner();
    assert_eq!(p.key_down(KeyCode::RETURN).map(|a| a.is_return), Some(true));
    assert_eq!(
        p.key_down(KeyCode::KEYPAD_ENTER).map(|a| a.is_return),
        Some(true)
    );
    assert_eq!(p.key_down(KeyCode::A).map(|a| a.is_return), Some(false));
}

#[test]
fn unknown_key_is_ignored() {
    let mut p = planner();
    assert!(p.key_down(KeyCode(0x47)).is_none());
    assert!(p.key_up(KeyCode(0x47)).is_none());
}

#[test]
fn f_keys_target_the_strip() {
    let mut p = planner();
    let a = p.key_down(KeyCode::F1).expect("an assignment");
    assert!(a.target.y < KeyboardGeometry::ROW_ORIGIN);
    assert_eq!(a.paw, Paw::Left);
}

#[test]
fn fast_burst_retargets_without_queue() {
    let mut p = planner();
    let keys = [
        KeyCode::H,
        KeyCode::E,
        KeyCode::L,
        KeyCode::L,
        KeyCode::O,
        KeyCode::SPACE,
        KeyCode::W,
        KeyCode::O,
        KeyCode::R,
        KeyCode::L,
        KeyCode::D,
    ];
    for i in 0..30 {
        assert!(p.key_down(keys[i % keys.len()]).is_some());
    }
    assert!(p.held().is_empty());
}

#[test]
fn caps_lock_is_a_tap_not_a_hold() {
    let mut p = planner();
    assert_eq!(p.key_down(KeyCode::CAPS_LOCK).map(|a| a.hold), Some(false));
    assert!(p.held().is_empty());
}
