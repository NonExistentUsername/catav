//! `CatKitTests/AttentionBudgetTests.swift`. `NudgeEveryTick` and `nudgingCat` are shared with
//! other test files, so they live in `tests/support`.

mod support;

use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::priority::Priority;
use catav_core::behavior::reactions::attention_budget::AttentionBudget;
use catav_core::keyboard::key_code::KeyCode;
use support::nudging_cat;
use support::test_cat::Frame;

fn nudges(frames: &[Frame]) -> Vec<&Frame> {
    frames
        .iter()
        .filter(|f| f.output.gestures.iter().any(|g| g.name == "nudge"))
        .collect()
}

#[test]
fn budget_refills_one_per_twenty_seconds_up_to_three() {
    let mut b = AttentionBudget::new();
    let spent: Vec<bool> = [0.0, 0.0, 0.0, 0.0, 19.9, 20.0]
        .iter()
        .map(|&t| b.spend(t))
        .collect();
    assert_eq!(spent, [true, true, true, false, false, true]);
    let mut later = AttentionBudget::new();
    for _ in 0..3 {
        later.spend(0.0);
    }
    let after_gap: Vec<bool> = (0..4).map(|_| later.spend(1_000.0)).collect();
    assert_eq!(after_gap, [true, true, true, false]);
}

#[test]
fn ambient_reactions_are_throttled() {
    let mut cat = nudging_cat(Priority::AMBIENT);
    let frames = cat.run(61.0);
    let nudges = nudges(&frames);
    assert_eq!(nudges.len(), 6);
    let first_three: Vec<f64> = nudges.iter().take(3).map(|f| f.t).collect();
    assert_eq!(first_three, [0.0, 1.0 / 30.0, 2.0 / 30.0]);
}

#[test]
fn ambient_reactions_wait_while_typing() {
    let mut cat = nudging_cat(Priority::AMBIENT);
    for k in 0..=20 {
        cat.press(KeyCode::A, (k as f64) * 0.5);
    }
    let frames = cat.run(14.0);
    let first = nudges(&frames)
        .first()
        .map(|f| f.t)
        .expect("a nudge after typing stops");
    assert!((first - 11.5).abs() < 1e-9);
}

/// The whole ambient band (offsets up to ±50) is budgeted, not just the band's exact value.
#[test]
fn the_whole_ambient_band_is_budgeted() {
    for p in [
        Priority::AMBIENT + 20,
        Priority::AMBIENT + 49,
        Priority::AMBIENT - 20,
    ] {
        let frames = nudging_cat(p).run(61.0);
        assert_eq!(nudges(&frames).len(), 6, "{p}");
    }
    let work = nudging_cat(Priority::WORK - 50).run(2.0);
    assert_eq!(nudges(&work).len(), 61);
}

#[test]
fn only_ambient_reactions_are_budgeted() {
    let mut cat = nudging_cat(Priority::WORK);
    let frames = cat.run(60.0);
    assert_eq!(nudges(&frames).len(), 1_801);
    let mut typing = nudging_cat(Priority::AMBIENT);
    typing.press(KeyCode::RETURN, 1.0);
    typing.run(1.1);
    assert!(typing.gestures().contains(&Gesture::enter_tap()));
}
