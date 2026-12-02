//! `CatKitTests/PopcornTests.swift`.

mod support;

use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::{PropID, PropState};
use catav_core::behavior::senses::projection::Projection;
use catav_core::behavior::senses::stimulus::ActivityStarted;
use catav_core::geom::Point;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::modules::popcorn::popcorn_bucket::PopcornBucket;
use catav_core::modules::popcorn::popcorn_fact::{Popcorn, PopcornProjection};
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use support::frame_at;
use support::test_cat::{Frame, TestCat};

fn cat_at(fps: f64) -> TestCat {
    TestCat::with(BehaviorCatalog::standard(), BrainConfig::new(), fps, false)
}

fn video(on: bool) -> VideoPlayingChanged {
    VideoPlayingChanged { on }
}

fn bucket(f: &Frame) -> Option<PropState> {
    f.output
        .props
        .iter()
        .find(|p| p.id == PropID::POPCORN_BUCKET)
        .copied()
}

/// The activities the cat started, with when.
fn snacks(cat: &TestCat) -> Vec<(f64, Activity)> {
    cat.frames()
        .iter()
        .filter_map(|f| f.output.started_activity.clone().map(|a| (f.t, a)))
        .collect()
}

fn first_start(cat: &TestCat, a: &Activity) -> f64 {
    cat.frames()
        .iter()
        .find(|f| f.output.started_activity.as_ref() == Some(a))
        .expect("it started")
        .t
}

#[test]
fn session_survives_short_gaps_and_ends_after_twenty_seconds() {
    // Review Focus 1
    let mut cat = cat_at(10.0);
    cat.send(video(true), 1.0);
    cat.send(video(false), 10.0);
    cat.send(video(true), 25.0);
    cat.send(video(false), 40.0);
    cat.run(61.0);
    assert_ne!(frame_at(&cat, 3.9).output.mode, Mode::WATCHING_VIDEO);
    assert!(bucket(frame_at(&cat, 3.9)).is_none());
    assert_eq!(frame_at(&cat, 4.0).output.mode, Mode::WATCHING_VIDEO);
    assert!(bucket(frame_at(&cat, 4.0)).is_some());
    assert!(
        cat.frames()
            .iter()
            .filter(|f| f.t >= 4.0 && f.t < 59.9)
            .all(|f| f.output.mode == Mode::WATCHING_VIDEO && bucket(f).is_some())
    );
    assert!(bucket(frame_at(&cat, 59.9)).is_some());
    assert!(bucket(frame_at(&cat, 60.1)).is_none());
    assert_ne!(frame_at(&cat, 60.1).output.mode, Mode::WATCHING_VIDEO);
}

#[test]
fn snacking_pace_and_refill() {
    // Review Focus 3
    let mut cat = cat_at(10.0);
    cat.send(video(true), 0.0);
    cat.run(340.0);
    let snacks = snacks(&cat);
    assert_eq!(snacks.first().map(|s| &s.1), Some(&Activity::eat_popcorn()));
    assert!((snacks.first().map(|s| s.0).unwrap_or(0.0) - 30.0).abs() < 0.05);
    assert!(snacks.len() > 16);
    assert!(
        snacks
            .iter()
            .take(15)
            .all(|s| s.1 == Activity::eat_popcorn())
    );
    assert_eq!(snacks[15].1, Activity::refill_popcorn());
    assert_eq!(snacks[16].1, Activity::eat_popcorn());
    let gaps: Vec<f64> = snacks
        .iter()
        .skip(1)
        .zip(&snacks)
        .take(14)
        .map(|(b, a)| b.0 - a.0)
        .collect();
    let longest: f64 = 25.0 * 1.15 + 1.6 + 0.1;
    assert!(gaps.iter().all(|g| *g <= longest));
    let early: f64 = gaps.iter().take(3).fold(0.0, |s, g| s + g) / 3.0;
    let late: f64 = gaps[gaps.len() - 3..].iter().fold(0.0, |s, g| s + g) / 3.0;
    assert!(late > early + 8.0);
    // The fill counts down a piece per bite, is empty before the refill and full after it.
    assert_eq!(bucket(frame_at(&cat, 29.9)).map(|b| b.fill), Some(1.0));
    let fill = bucket(frame_at(&cat, snacks[0].0 + 0.1)).map(|b| b.fill);
    assert!((fill.unwrap_or(0.0) - 14.0 / 15.0).abs() < 1e-9);
    assert_eq!(
        bucket(frame_at(&cat, snacks[15].0 - 0.1)).map(|b| b.fill),
        Some(0.0)
    );
    assert_eq!(
        bucket(frame_at(&cat, snacks[15].0 + 0.1)).map(|b| b.fill),
        Some(1.0)
    );
    // The bucket goes for a refill soon after it empties.
    assert!(snacks[15].0 - snacks[14].0 < 5.0);
}

#[test]
fn bucket_stays_through_interruptions() {
    // Review Focus 2
    let mut cat = cat_at(10.0);
    cat.send(video(true), 0.0);
    cat.r#type("watching", 40.0, 0.2);
    cat.stroke(50.0, 51.0);
    cat.run(52.0);
    let typing: Vec<&Frame> = cat
        .frames()
        .iter()
        .filter(|f| f.t >= 40.1 && f.t <= 41.4)
        .collect();
    assert!(
        typing
            .iter()
            .all(|f| f.output.mode == Mode::TYPING && bucket(f).is_some())
    );
    let fills: Vec<f64> = typing
        .iter()
        .filter_map(|f| bucket(f).map(|b| b.fill))
        .collect();
    assert!(!fills.is_empty() && fills.iter().all(|f| *f == fills[0]));
    assert_eq!(frame_at(&cat, 51.0).output.mode, Mode::PETTING);
    assert!(bucket(frame_at(&cat, 51.0)).is_some());

    let mut napper = cat_at(10.0);
    napper.nap(1.0);
    napper.send(video(true), 2.0);
    napper.run(8.0);
    assert_eq!(napper.mode(), Mode::ASLEEP);
    assert!(bucket(frame_at(&napper, 4.9)).is_none());
    assert!(bucket(frame_at(&napper, 5.0)).is_some());
}

#[test]
fn nap_now_wins_over_watching() {
    // Final review: Nap Now was ignored during a video
    let mut cat = cat_at(10.0);
    cat.send(video(true), 0.0);
    cat.nap(10.0);
    cat.run(12.0);
    assert_eq!(frame_at(&cat, 11.0).output.mode, Mode::ASLEEP);
    assert!(bucket(frame_at(&cat, 11.0)).is_some());
}

#[test]
fn short_clips_bring_no_bucket() {
    // Final review: a 2 s clip brought the bucket for ~20 s
    let mut cat = cat_at(10.0);
    cat.send(video(true), 0.0);
    cat.send(video(false), 2.0);
    cat.run(25.0);
    assert!(
        !cat.frames()
            .iter()
            .any(|f| bucket(f).is_some() || f.output.mode == Mode::WATCHING_VIDEO)
    );
}

#[test]
fn switching_popcorn_off_takes_the_bucket_away_now() {
    // Final review: it took 20 s
    let mut cat = cat_at(10.0);
    cat.send(video(true), 0.0);
    let mut off = BrainConfig::new();
    off.modules.set_on(ModuleID::POPCORN, false);
    cat.set(off, 40.0);
    cat.send(video(false), 40.0); // as the app does when popcorn turns off
    cat.run(41.0);
    assert!(bucket(frame_at(&cat, 39.9)).is_some());
    assert!(bucket(frame_at(&cat, 40.1)).is_none());
    assert_ne!(frame_at(&cat, 40.1).output.mode, Mode::WATCHING_VIDEO);
}

#[test]
fn watching_keeps_the_cat_awake() {
    let mut cat = cat_at(5.0);
    cat.send(video(true), 0.0);
    cat.run(600.0);
    assert_eq!(cat.mode(), Mode::WATCHING_VIDEO);
    assert!(!cat.frames().iter().any(|f| f.output.mode == Mode::ASLEEP));
}

#[test]
fn heap_lowers_in_three_stages() {
    let stages: Vec<i64> = (0..=15)
        .map(|k| PopcornBucket::stage(k as f64 / 15.0))
        .collect();
    assert_eq!(stages, [2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 0]);
}

#[test]
fn trace_explains_popcorn() {
    let mut cat = TestCat::with(BehaviorCatalog::standard(), BrainConfig::new(), 10.0, true);
    cat.send(video(true), 0.0);
    cat.run(31.0);
    let lines: Vec<String> = cat
        .frames()
        .iter()
        .flat_map(|f| f.output.decisions.iter().map(|d| d.to_string()))
        .collect();
    assert!(lines.contains(&"mode idle → watchingVideo (420 WatchingVideo)".to_string()));
    assert!(lines.contains(&"started eatPopcorn".to_string()));
}

#[test]
fn popcorn_motion_refills_behind_the_keyboard_and_holds_a_kernel() {
    let mut cat = cat_at(30.0);
    cat.send(video(true), 0.0);
    cat.run(33.0);
    let snack = first_start(&cat, &Activity::eat_popcorn());
    let poses: Vec<(f64, bool)> = cat
        .frames()
        .iter()
        .filter(|f| f.t >= snack && f.t <= snack + 1.6)
        .filter_map(|f| {
            f.pose
                .props
                .iter()
                .find(|p| p.id == PropID::POPCORN_BUCKET)
                .map(|p| (f.t - snack, p.holding))
        })
        .collect();
    assert!(poses.iter().any(|p| p.1));
    assert!(
        poses
            .iter()
            .filter(|p| p.0 < 0.2 || p.0 > 1.3)
            .all(|p| !p.1)
    );

    // A refill drops the bucket out of sight and brings it back up.
    let mut refill = cat_at(30.0);
    refill.send(video(true), 0.0);
    refill.play(&Activity::refill_popcorn(), 5.0);
    refill.run(7.0);
    let start = first_start(&refill, &Activity::refill_popcorn());
    let drops: Vec<f64> = refill
        .frames()
        .iter()
        .filter(|f| f.t >= start && f.t <= start + 1.2)
        .filter_map(|f| {
            f.pose
                .props
                .iter()
                .find(|p| p.id == PropID::POPCORN_BUCKET)
                .map(|p| p.drop)
        })
        .collect();
    let max = drops.iter().copied().reduce(catav_core::math::max);
    let min = drops.iter().copied().reduce(catav_core::math::min);
    assert!(max.unwrap_or(0.0) >= 38.0);
    assert!(min.unwrap_or(0.0) < -1.0); // the small bounce above rest as it pops back up
    assert!(drops.last().copied().unwrap_or(99.0).abs() < 0.5);
}

#[test]
fn a_bite_cut_short_shows_no_kernel() {
    let mut probe = cat_at(30.0);
    probe.send(video(true), 0.0);
    probe.run(33.0);
    let snack = first_start(&probe, &Activity::eat_popcorn());

    let mut cat = cat_at(30.0);
    cat.send(video(true), 0.0);
    cat.press(KeyCode::A, snack + 0.6);
    cat.run(snack + 2.0);
    let after: Vec<&Frame> = cat.frames().iter().filter(|f| f.t > snack + 0.6).collect();
    assert!(!after.is_empty());
    assert!(after.iter().all(|f| {
        f.pose
            .props
            .iter()
            .find(|p| p.id == PropID::POPCORN_BUCKET)
            .map(|p| p.holding)
            != Some(true)
    }));
}

#[test]
fn a_refill_cut_short_keeps_the_heap_empty_until_the_bucket_is_down() {
    let mut cat = cat_at(30.0);
    cat.send(video(true), 0.0);
    cat.play(&Activity::refill_popcorn(), 5.0);
    cat.run(5.2);
    let start = first_start(&cat, &Activity::refill_popcorn());
    cat.press(KeyCode::A, start + 0.1);
    cat.run(start + 1.2);
    let fill = |f: &Frame| {
        f.pose
            .props
            .iter()
            .find(|p| p.id == PropID::POPCORN_BUCKET)
            .map(|p| p.fill)
    };
    assert!(fill(frame_at(&cat, start - 0.1)).unwrap_or(0.0) > 0.0);
    let down: Vec<&Frame> = cat
        .frames()
        .iter()
        .filter(|f| f.t >= start && f.t < start + 0.44)
        .collect();
    assert!(!down.is_empty());
    assert!(down.iter().all(|f| fill(f) == Some(0.0)));
}

#[test]
fn popcorn_counts_on_activity_started() {
    let mut projection = PopcornProjection::new();
    let mut facts = BrainFacts::new(BrainConfig::new(), 0.0);
    projection.receive(&video(true), &mut facts, 0.0);
    projection.receive(
        &ActivityStarted {
            activity: Activity::eat_popcorn(),
        },
        &mut facts,
        30.0,
    );
    let p = facts.fact::<Popcorn>();
    assert_eq!(p.pieces_left, 14);
    assert_eq!(p.bites, 1);
    assert!(p.next_snack_at > 30.0 + Activity::eat_popcorn().duration);
}

#[test]
fn a_video_session_does_not_shift_idle_picks() {
    let run = |video_on: bool| -> Vec<Activity> {
        let mut config = BrainConfig::new();
        config.set_sleep_delay(900.0);
        let mut cat = TestCat::with(BehaviorCatalog::standard(), config, 10.0, false);
        for k in 0..10 {
            cat.pointer(Point::new(10.0 + k as f64, 10.0), k as f64 * 20.0);
        }
        if video_on {
            cat.send(video(true), 1.0);
            cat.send(video(false), 20.0);
        }
        cat.run(200.0);
        cat.started_activities()
            .into_iter()
            .filter(|a| *a != Activity::eat_popcorn() && *a != Activity::refill_popcorn())
            .collect()
    };
    let a = run(true);
    let b = run(false);
    let b_prefix: Vec<Activity> = b.iter().take(a.len()).cloned().collect();
    assert!(a.len() >= 3 && a == b_prefix);
}
