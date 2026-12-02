//! `CatKitTests/HeadphonesTests.swift`. `detectionTable` (`HeadphonesDetection`, the Mac's audio
//! devices) is phase 3; `theThemeAccessoryUsesTheSharedArt` and `HeadphonesLookTests` (the
//! drawing) are phase 2.

mod support;

use catav_core::animation::layers::props_layer::{PropPose, PropsLayer};
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::PropID;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use support::frame_at;
use support::test_cat::{Frame, TestCat};

fn worn(f: &Frame) -> bool {
    f.output.props.iter().any(|p| p.id == PropID::HEADPHONES)
}

fn pose(f: &Frame) -> Option<&PropPose> {
    f.pose.props.iter().find(|p| p.id == PropID::HEADPHONES)
}

fn puts(cat: &TestCat) -> usize {
    cat.gestures()
        .iter()
        .filter(|g| **g == Gesture::put_on_headphones())
        .count()
}

fn headphones(on: bool) -> HeadphonesChanged {
    HeadphonesChanged { on }
}

#[test]
fn on_and_off_show_and_hide_them() {
    let mut cat = TestCat::new();
    cat.send(headphones(true), 1.0);
    cat.send(headphones(false), 3.0);
    cat.run(4.0);
    assert!(worn(frame_at(&cat, 1.1)));
    assert!(!worn(frame_at(&cat, 3.1)));
    assert!(
        cat.frames()
            .iter()
            .filter(|f| f.t > 3.0 && f.t < 3.35)
            .any(|f| pose(f).map(|p| p.leaving).unwrap_or(0.0) > 0.0)
    );
}

#[test]
fn put_on_gesture_when_awake_and_idle() {
    let mut idle = TestCat::new();
    idle.send(headphones(true), 1.0);
    idle.run(2.0);
    assert_eq!(puts(&idle), 1);

    let mut typing = TestCat::new();
    typing.r#type("hello world", 0.8, 0.06);
    typing.send(headphones(true), 1.0);
    typing.run(2.0);
    assert_eq!(puts(&typing), 0);
    assert!(worn(frame_at(&typing, 1.5)));
}

#[test]
fn appears_at_the_marker() {
    let mut cat = TestCat::new();
    cat.send(headphones(true), 1.0);
    cat.run(3.0);
    let start = cat
        .frames()
        .iter()
        .find(|f| f.output.gestures.contains(&Gesture::put_on_headphones()))
        .expect("the gesture played")
        .t;
    let marker = start + 0.45;
    assert!(
        cat.frames()
            .iter()
            .filter(|f| f.t >= start && f.t < marker - 0.02)
            .all(|f| pose(f).map(|p| p.shown).unwrap_or(0.0) == 0.0)
    );
    let shown = pose(frame_at(&cat, marker + PropsLayer::POP_IN + 0.05)).map(|p| p.shown);
    assert!((shown.unwrap_or(0.0) - 1.0).abs() < 0.02);

    let mut typing = TestCat::new();
    typing.r#type("hello world", 0.8, 0.06);
    typing.send(headphones(true), 1.0);
    typing.run(2.0);
    let shown = pose(frame_at(&typing, 1.0 + PropsLayer::POP_IN + 0.1)).map(|p| p.shown);
    assert!((shown.unwrap_or(0.0) - 1.0).abs() < 0.02);
}

#[test]
fn asleep_gets_headphones_without_waking() {
    // Review Focus 2
    let mut cat = TestCat::new();
    cat.nap(1.0);
    cat.send(headphones(true), 2.0);
    cat.run(10.0);
    assert_eq!(frame_at(&cat, 3.0).output.mode, Mode::ASLEEP);
    assert!(worn(frame_at(&cat, 3.0)));
    assert_eq!(puts(&cat), 0);
}

#[test]
fn flapping_headphones_dont_spam_the_gesture() {
    // Review Focus 1
    let mut cat = TestCat::new();
    for i in 0..7 {
        let t = 1.0 + i as f64 * 0.5; // stride(from: 1.0, through: 4.0, by: 0.5)
        cat.send(headphones(i % 2 == 0), t);
    }
    cat.run(6.0);
    assert!(puts(&cat) <= 3);
}

#[test]
fn switch_off_takes_them_off() {
    // Review Focus 4
    let mut cat = TestCat::new();
    cat.send(headphones(true), 1.0);
    let mut off = BrainConfig::new();
    off.modules.set_on(ModuleID::HEADPHONES, false);
    cat.set(off, 2.0);
    cat.set(BrainConfig::new(), 3.0);
    cat.run(3.5);
    assert!(!worn(frame_at(&cat, 2.1)));
    assert!(worn(frame_at(&cat, 3.1)));
}
