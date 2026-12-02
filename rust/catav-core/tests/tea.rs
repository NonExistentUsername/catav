//! `CatKitTests/TeaTests.swift`: `TeaTests`, `TeaMotionTests` and `TeaReviewFixTests`.
//! `steamDrifts` (`TeaMugDrawing`'s steam) is phase 2; `localTimeIsGregorian` (`LocalTime.make`,
//! the Mac shell's calendar) is phase 3.

mod support;

use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::geom::Point;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::math::max;
use catav_core::modules::popcorn::popcorn_module::PopcornModule;
use catav_core::modules::popcorn::tea_mug::TeaMug;
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use support::frame_at;
use support::test_cat::{Frame, TestCat};

fn first_start(cat: &TestCat, a: &Activity) -> f64 {
    cat.frames()
        .iter()
        .find(|f| f.output.started_activity.as_ref() == Some(a))
        .expect("it started")
        .t
}

fn mug(f: &Frame) -> Option<&PropPose> {
    f.pose.props.iter().find(|p| p.id == PropID::TEA_MUG)
}

// MARK: - TeaTests

fn cup(f: &Frame) -> Option<PropID> {
    f.output
        .props
        .iter()
        .find(|p| p.id == PropID::TEA_MUG || p.id == PropID::POPCORN_BUCKET)
        .map(|p| p.id)
}

fn config(snack: f64) -> BrainConfig {
    let mut c = BrainConfig::new();
    c.modules.set(PopcornModule::SNACK, snack);
    c
}

fn watching(snack: f64, month: i64, day: i64) -> TestCat {
    let mut cat = TestCat::with(BehaviorCatalog::standard(), config(snack), 10.0, false);
    cat.send(LocalTime::new(month, day, 43200.0, false), 0.0);
    cat.send(VideoPlayingChanged { on: true }, 0.1);
    cat
}

#[test]
fn auto_means_tea_in_winter() {
    let mut winter = watching(0.0, 12, 15);
    winter.run(5.0);
    assert_eq!(cup(frame_at(&winter, 4.5)), Some(PropID::TEA_MUG));
    let mut summer = watching(0.0, 7, 10);
    summer.run(5.0);
    assert_eq!(cup(frame_at(&summer, 4.5)), Some(PropID::POPCORN_BUCKET));
    let mut popcorn = watching(1.0, 12, 15);
    popcorn.run(5.0);
    assert_eq!(cup(frame_at(&popcorn, 4.5)), Some(PropID::POPCORN_BUCKET));
    let mut tea = watching(2.0, 7, 10);
    tea.run(5.0);
    assert_eq!(cup(frame_at(&tea, 4.5)), Some(PropID::TEA_MUG));
}

#[test]
fn tea_keeps_popcorns_pace() {
    let mut cat = watching(2.0, 7, 10);
    cat.run(340.0);
    let snacks: Vec<(f64, Activity)> = cat
        .frames()
        .iter()
        .filter_map(|f| f.output.started_activity.clone().map(|a| (f.t, a)))
        .collect();
    assert_eq!(snacks.first().map(|s| &s.1), Some(&Activity::sip_tea()));
    assert!((snacks.first().map(|s| s.0).unwrap_or(0.0) - 30.1).abs() < 0.15);
    assert!(snacks.len() > 16);
    assert!(snacks.iter().take(15).all(|s| s.1 == Activity::sip_tea()));
    assert_eq!(snacks[15].1, Activity::refill_tea());
    let mug = |t: f64| {
        frame_at(&cat, t)
            .output
            .props
            .iter()
            .find(|p| p.id == PropID::TEA_MUG)
            .map(|p| p.fill)
    };
    assert_eq!(mug(29.9), Some(1.0));
    assert!((mug(snacks[0].0 + 0.1).unwrap_or(0.0) - 14.0 / 15.0).abs() < 1e-9);
}

#[test]
fn snack_is_fixed_for_the_session() {
    // Review Focus 2
    let mut cat = watching(0.0, 12, 15);
    cat.send(LocalTime::new(3, 1, 0.0, false), 10.0);
    cat.set(config(1.0), 12.0);
    cat.send(VideoPlayingChanged { on: false }, 25.0);
    cat.send(VideoPlayingChanged { on: true }, 50.0);
    cat.run(55.0);
    assert_eq!(cup(frame_at(&cat, 20.0)), Some(PropID::TEA_MUG));
    assert_eq!(cup(frame_at(&cat, 54.0)), Some(PropID::POPCORN_BUCKET));
}

#[test]
fn unknown_date_means_popcorn() {
    // Review Focus 1
    let mut cat = TestCat::with(BehaviorCatalog::standard(), BrainConfig::new(), 10.0, false);
    cat.send(VideoPlayingChanged { on: true }, 0.1);
    cat.run(5.0);
    assert_eq!(cup(frame_at(&cat, 4.5)), Some(PropID::POPCORN_BUCKET));
}

// MARK: - TeaMotionTests

fn tea_cat(fps: f64) -> TestCat {
    let mut cat = TestCat::with(BehaviorCatalog::standard(), config(2.0), fps, false);
    cat.send(VideoPlayingChanged { on: true }, 0.0);
    cat
}

#[test]
fn mug_is_held_during_a_sip() {
    let mut cat = tea_cat(30.0);
    cat.run(33.0);
    let start = first_start(&cat, &Activity::sip_tea());
    // "grab" at 0.58 s, "down" at 1.88 s (markers arrive a frame late).
    let during: Vec<&Frame> = cat
        .frames()
        .iter()
        .filter(|f| f.t > start + 0.7 && f.t < start + 1.8)
        .collect();
    assert!(
        !during.is_empty()
            && during
                .iter()
                .all(|f| mug(f).map(|m| m.holding) == Some(true))
    );
    assert!(
        cat.frames()
            .iter()
            .filter(|f| f.t > start + 1.98 && f.t < start + 2.1)
            .all(|f| mug(f).map(|m| m.holding) == Some(false))
    );
}

#[test]
fn a_sip_cut_short_puts_the_mug_down() {
    // Review Focus 4
    let mut probe = tea_cat(30.0);
    probe.run(31.0);
    let start = first_start(&probe, &Activity::sip_tea());
    let mut cat = tea_cat(30.0);
    cat.press(KeyCode::K, start + 0.8);
    cat.run(start + 2.0);
    assert!(
        cat.frames()
            .iter()
            .filter(|f| f.t > start + 0.9)
            .all(|f| mug(f).map(|m| m.holding) != Some(true))
    );
}

// MARK: - TeaReviewFixTests

/// Where the mug is drawn: on the desk, or carried by the paw from its grip point.
fn mug_center(f: &Frame) -> Point {
    let rest = Point::new(TeaMug::CX, 100.0);
    if mug(f).map(|m| m.holding) != Some(true) {
        return rest;
    }
    let paw = f.pose.paw_l.target;
    Point::new(
        rest.x + paw.x - TeaMug::GRIP.x,
        rest.y + paw.y - TeaMug::GRIP.y,
    )
}

/// Final review: the mug hopped ~5 units when taken and ~16 when set down (the paw lags its target).
#[test]
fn mug_does_not_jump_when_taken_or_set_down() {
    let mut cat = tea_cat(60.0);
    cat.run(33.0);
    let mut worst: f64 = 0.0;
    for (a, b) in cat.frames().iter().zip(cat.frames().iter().skip(1)) {
        if mug(a).map(|m| m.holding) == mug(b).map(|m| m.holding) {
            continue;
        }
        let (pa, pb) = (mug_center(a), mug_center(b));
        worst = max(worst, (pb.x - pa.x).hypot(pb.y - pa.y));
    }
    assert!(worst < 1.5);
}

/// Final review: a session ending (or popcorn switched off) mid-sip left the mug riding the paw,
/// then vanishing.
#[test]
fn a_leaving_mug_is_never_held() {
    let mut probe = tea_cat(30.0);
    probe.run(31.0);
    let start = first_start(&probe, &Activity::sip_tea());
    let mut cat = tea_cat(30.0);
    let mut off = config(2.0);
    off.modules.set_on(ModuleID::POPCORN, false);
    cat.set(off, start + 0.8);
    cat.run(start + 2.0);
    assert!(
        !cat.frames()
            .iter()
            .any(|f| mug(f).map(|m| m.leaving).unwrap_or(0.0) > 0.0
                && mug(f).map(|m| m.holding) == Some(true))
    );
}
