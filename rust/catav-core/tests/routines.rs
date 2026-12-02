//! `CatKitTests/RoutinesTests.swift`: `RoutinesTests` and `RoutineArtTests`.

mod support;

use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, CatBrain};
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::props::{PropID, PropState};
use catav_core::behavior::senses::stimulus::{ActivityReport, BedtimeChanged};
use catav_core::geom::Point;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::math::max;
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use catav_core::modules::routines::routines_fact::Routines;
use catav_core::modules::routines::routines_module::RoutinesModule;
use support::frame_at;
use support::test_cat::{Frame, TestCat};

// MARK: - RoutinesTests

/// Swift's `cat(often:eats:washes:litter:paperClip:sleepDelay:fps:until:configure:)`; `Setup`'s
/// default is Swift's defaults.
#[derive(Clone, Copy)]
struct Setup {
    often: f64,
    eats: bool,
    washes: bool,
    litter: bool,
    paper_clip: bool,
    sleep_delay: f64,
    fps: f64,
}

impl Default for Setup {
    fn default() -> Setup {
        Setup {
            often: 1.0,
            eats: true,
            washes: true,
            litter: true,
            paper_clip: true,
            sleep_delay: 120.0,
            fps: 2.0,
        }
    }
}

/// An idle cat (no input at all) with routines configured, run at `fps` until `end`.
fn cat_with(s: Setup, end: f64, configure: impl FnOnce(&mut TestCat)) -> TestCat {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(s.sleep_delay);
    c.modules.set(RoutinesModule::OFTEN, s.often);
    c.modules.set(RoutinesModule::EATS, s.eats);
    c.modules.set(RoutinesModule::WASHES, s.washes);
    c.modules.set(RoutinesModule::LITTER, s.litter);
    c.modules.set(RoutinesModule::PAPER_CLIP, s.paper_clip);
    let mut cat = TestCat::with(BehaviorCatalog::standard(), c, s.fps, false);
    configure(&mut cat);
    cat.run(end);
    cat
}

fn cat(s: Setup, end: f64) -> TestCat {
    cat_with(s, end, |_| {})
}

/// Often, meals only, an hour's sleep delay: the first-meal configuration.
fn meals(fps: f64) -> Setup {
    Setup {
        often: 2.0,
        washes: false,
        litter: false,
        sleep_delay: 3600.0,
        fps,
        ..Setup::default()
    }
}

fn started(cat: &TestCat) -> Vec<(f64, Activity)> {
    let kinds = [
        Activity::eat_meal(),
        Activity::wash(),
        Activity::litter_trip(),
    ];
    cat.frames()
        .iter()
        .filter_map(|f| f.output.started_activity.clone().map(|a| (f.t, a)))
        .filter(|(_, a)| kinds.contains(a))
        .collect()
}

fn shows(f: &Frame, id: PropID) -> bool {
    f.output.props.iter().any(|p| p.id == id)
}

#[test]
fn nothing_before_90_seconds() {
    let c = cat(
        Setup {
            often: 2.0,
            fps: 10.0,
            ..Setup::default()
        },
        89.0,
    );
    assert!(!c.frames().iter().any(|f| f.output.mode == Mode::ROUTINE));
}

#[test]
fn a_routine_plays_and_ends() {
    let c = cat(
        Setup {
            often: 2.0,
            eats: false,
            litter: false,
            sleep_delay: 3600.0,
            ..Setup::default()
        },
        1500.0,
    );
    let first = started(&c).first().cloned();
    assert_eq!(first.as_ref().map(|s| &s.1), Some(&Activity::wash()));
    let Some((t0, _)) = first else { return };
    assert!(t0 >= 90.0);
    let wash = Activity::wash().duration;
    assert!(
        c.frames()
            .iter()
            .filter(|f| f.t > t0 + 1.0 && f.t < t0 + wash - 1.0)
            .all(|f| f.output.mode == Mode::ROUTINE)
    );
    let after = c.frames().iter().find(|f| f.t > t0 + wash + 1.0);
    assert_ne!(after.map(|f| f.output.mode), Some(Mode::ROUTINE));
}

#[test]
fn toggles_are_honoured() {
    let c = cat(
        Setup {
            often: 2.0,
            washes: false,
            litter: false,
            ..Setup::default()
        },
        3.0 * 3600.0,
    );
    let s = started(&c);
    assert!(!s.is_empty());
    assert!(s.iter().all(|(_, a)| *a == Activity::eat_meal()));
}

#[test]
fn cooldowns() {
    // Review Focus 4: a long absence
    let c = cat(
        Setup {
            often: 2.0,
            fps: 1.0,
            ..Setup::default()
        },
        6.0 * 3600.0,
    );
    let s = started(&c);
    assert!(s.len() >= 4); // routines did happen …
    let mut kinds: Vec<&str> = s.iter().map(|(_, a)| a.name).collect();
    kinds.sort();
    kinds.dedup();
    assert_eq!(kinds.len(), 3); // … all three kinds
    let times =
        |a: Activity| -> Vec<f64> { s.iter().filter(|(_, b)| *b == a).map(|(t, _)| *t).collect() };
    let eats = times(Activity::eat_meal());
    let litters = times(Activity::litter_trip());
    assert!(eats.windows(2).all(|w| w[1] - w[0] >= 2.0 * 3600.0));
    assert!(litters.windows(2).all(|w| w[1] - w[0] >= 3.0 * 3600.0));
    let asleep = c
        .frames()
        .iter()
        .filter(|f| f.output.mode == Mode::ASLEEP)
        .count();
    assert!(asleep > c.frames().len() / 2); // naps fill the rest
}

#[test]
fn wakes_between_naps() {
    let c = cat(
        Setup {
            often: 2.0,
            sleep_delay: 30.0,
            fps: 1.0,
            ..Setup::default()
        },
        2.0 * 3600.0,
    );
    let s = started(&c);
    // The cat fell asleep at 30 s, before any routine could start; one came between naps.
    assert!(s.iter().any(|(t, _)| *t > 900.0));
    let Some(&(t, _)) = s.iter().find(|(t, _)| *t > 900.0) else {
        return;
    };
    assert!(
        c.frames()
            .iter()
            .any(|f| f.t > t - 60.0 && f.t < t - 2.0 && f.output.mode == Mode::ASLEEP)
    );
    assert!(
        c.frames()
            .iter()
            .any(|f| f.t > t + 40.0 && f.output.mode == Mode::ASLEEP)
    );
}

#[test]
fn nap_now_is_never_interrupted() {
    let c = cat_with(
        Setup {
            often: 2.0,
            fps: 1.0,
            ..Setup::default()
        },
        2.0 * 3600.0,
        |c| c.nap(1.0),
    );
    assert!(!c.frames().iter().any(|f| f.output.mode == Mode::ROUTINE));
}

#[test]
fn typing_ends_it_at_once() {
    // Review Focus 1
    let probe = cat(meals(10.0), 1500.0);
    let t0 = started(&probe).first().expect("no meal").0;
    let c = cat_with(meals(10.0), t0 + 8.0, |c| c.press(KeyCode::A, t0 + 5.0));
    let after = c.frames().iter().find(|f| f.t > t0 + 5.15);
    assert_eq!(after.map(|f| f.output.mode), Some(Mode::TYPING));
    assert!(!after.map(|f| shows(f, PropID::FOOD_BOWL)).unwrap_or(true));
}

/// One of the app's idle reports, `t` seconds into an absence, from a clock that creeps by a few
/// milliseconds.
fn creeping_report(k: i64) -> (f64, ActivityReport) {
    let t = k as f64 * 0.5;
    let creep = (k % 7) as f64 * 0.002 + k as f64 * 0.00001;
    let since = max(0.0, t - creep);
    (
        t,
        ActivityReport {
            since_any_input: since,
            since_keyboard: since,
        },
    )
}

#[test]
fn the_apps_idle_reports_dont_look_like_a_return() {
    // The app reports idle time every 0.5 s from another clock: "now − idle" creeps by a few
    // milliseconds. That's the same absence, not the person coming back.
    let c = cat_with(
        Setup {
            often: 2.0,
            sleep_delay: 3600.0,
            ..Setup::default()
        },
        1500.0,
        |cat| {
            for k in 0..3000 {
                let (t, report) = creeping_report(k);
                cat.send(report, t);
            }
        },
    );
    assert!(!started(&c).is_empty());
    // And the schedule sees one absence throughout, not a new one at every report.
    let mut config = BrainConfig::new();
    config.set_sleep_delay(3600.0);
    config.modules.set(RoutinesModule::OFTEN, 2.0);
    let mut brain = CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        config,
        1,
        0.0,
        BehaviorCatalog::standard(),
    );
    let mut absences: Vec<f64> = vec![];
    for k in 1..1200 {
        let (t, report) = creeping_report(k);
        brain.receive(&report, t);
        let _ = brain.tick(t);
        if let Some(a) = brain.facts().fact::<Routines>().absence_of
            && !absences.contains(&a)
        {
            absences.push(a);
        }
    }
    assert_eq!(absences.len(), 1);
}

/// The time of the first meal for this configuration (the same run, picked by the schedule).
fn first_meal() -> Option<f64> {
    started(&cat(meals(10.0), 1500.0)).first().map(|s| s.0)
}

#[test]
fn the_pointer_ends_a_meal_at_once() {
    // Review Focus 1
    let t0 = first_meal().expect("no meal");
    let c = cat_with(meals(10.0), t0 + 9.0, |c| {
        c.pointer(Point::new(30.0, 30.0), t0 + 4.9); // the mouse moves
        c.pointer(Point::new(60.0, 40.0), t0 + 5.0);
    });
    let after = c.frames().iter().find(|f| f.t > t0 + 5.8).expect("a frame");
    assert!(after.pose.head_offset.dy < 6.0);
    assert!(!shows(after, PropID::FOOD_BOWL));
}

#[test]
fn petting_ends_a_meal_at_once() {
    let t0 = first_meal().expect("no meal");
    let c = cat_with(meals(10.0), t0 + 9.0, |c| c.stroke(t0 + 5.0, t0 + 8.0));
    let after = c.frames().iter().find(|f| f.t > t0 + 6.0).expect("a frame");
    assert!(after.pose.head_offset.dy < 6.0);
}

#[test]
fn the_pointer_brings_a_hidden_cat_back_up() {
    let litter = Setup {
        often: 2.0,
        eats: false,
        washes: false,
        sleep_delay: 3600.0,
        fps: 10.0,
        ..Setup::default()
    };
    let probe = cat(litter, 1500.0);
    let t0 = started(&probe).first().expect("no litter trip").0;
    let c = cat_with(litter, t0 + 9.0, |c| {
        c.pointer(Point::new(30.0, 30.0), t0 + 5.9); // the mouse moves
        c.pointer(Point::new(60.0, 40.0), t0 + 6.0);
    });
    let at = |t: f64| c.frames().iter().find(|f| f.t > t).expect("a frame");
    assert!(at(t0 + 5.5).pose.duck > 0.9);
    assert!(at(t0 + 6.7).pose.duck < 0.05);
}

#[test]
fn a_video_keeps_the_cat_watching() {
    // Review Focus 5: the video's mood outranks a routine
    let c = cat_with(
        Setup {
            often: 2.0,
            sleep_delay: 3600.0,
            ..Setup::default()
        },
        1800.0,
        |c| c.send(VideoPlayingChanged { on: true }, 1.0),
    );
    assert!(started(&c).is_empty());
}

/// Eight hours of absence at 1 fps, as often as `often`.
fn day(often: f64) -> Setup {
    Setup {
        often,
        sleep_delay: 120.0,
        fps: 1.0,
        ..Setup::default()
    }
}

#[test]
fn bedtime_makes_routines_rare() {
    // Review Focus 3
    let day_count = started(&cat(day(1.0), 8.0 * 3600.0)).len();
    let night = started(&cat_with(day(1.0), 8.0 * 3600.0, |c| {
        c.send(BedtimeChanged { on: true }, 0.0)
    }))
    .len();
    assert!(night * 2 < day_count);
}

#[test]
fn how_often_scales_routines() {
    let rarely = started(&cat(day(0.0), 8.0 * 3600.0)).len();
    let often = started(&cat(day(2.0), 8.0 * 3600.0)).len();
    assert!(rarely < often);
}

#[test]
fn no_routine_the_moment_time_jumps_while_asleep() {
    // a display wake: the overdue timer doesn't fire at once
    let mut config = BrainConfig::new();
    config.set_sleep_delay(30.0);
    config.modules.set(RoutinesModule::OFTEN, 2.0);
    let mut brain = CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        config,
        1,
        0.0,
        BehaviorCatalog::standard(),
    );
    for k in 0..200 {
        let _ = brain.tick(k as f64 * 0.5); // asleep by 30 s
    }
    let jump = brain.tick(5000.0);
    let next = brain.tick(5000.1);
    assert!(jump.mode == Mode::ASLEEP && next.mode == Mode::ASLEEP);
    assert_eq!(brain.facts().fact::<Routines>().due, None);
}

#[test]
fn all_toggles_off_naps_as_before() {
    // Review Focus 2
    let c = cat(
        Setup {
            often: 2.0,
            eats: false,
            washes: false,
            litter: false,
            paper_clip: false,
            ..Setup::default()
        },
        3600.0,
    );
    assert!(!c.frames().iter().any(|f| f.output.mode == Mode::ROUTINE));
}

#[test]
fn paper_clip_toggle_is_honoured() {
    let c = cat(
        Setup {
            often: 2.0,
            eats: false,
            washes: false,
            litter: false,
            ..Setup::default()
        },
        6.0 * 3600.0,
    );
    let kinds = [
        Activity::eat_meal(),
        Activity::wash(),
        Activity::litter_trip(),
        Activity::bat_paper_clip(),
    ];
    let clips: Vec<(f64, Activity)> = c
        .frames()
        .iter()
        .filter_map(|f| f.output.started_activity.clone().map(|a| (f.t, a)))
        .filter(|(_, a)| kinds.contains(a))
        .collect();
    assert!(!clips.is_empty());
    assert!(clips.iter().all(|(_, a)| *a == Activity::bat_paper_clip()));
    let times: Vec<f64> = clips.iter().map(|(t, _)| *t).collect();
    assert!(times.windows(2).all(|w| w[1] - w[0] >= 6.0 * 3600.0 - 1.0));
}

// MARK: - RoutineArtTests

fn art_cat(a: &Activity, end: f64, key_at: Option<f64>) -> TestCat {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(3600.0);
    let mut cat = TestCat::with(BehaviorCatalog::standard(), c, 10.0, false);
    cat.play(a, 1.0);
    if let Some(key_at) = key_at {
        cat.press(KeyCode::A, key_at);
    }
    cat.run(end);
    cat
}

fn prop(c: &TestCat, t: f64, id: PropID) -> Option<PropState> {
    frame_at(c, t)
        .output
        .props
        .iter()
        .find(|p| p.id == id)
        .copied()
}

#[test]
fn bowl_shows_while_eating() {
    let c = art_cat(&Activity::eat_meal(), 34.0, None);
    assert!(prop(&c, 0.5, PropID::FOOD_BOWL).is_none());
    let early = prop(&c, 5.0, PropID::FOOD_BOWL)
        .map(|p| p.fill)
        .unwrap_or(-1.0);
    let late = prop(&c, 26.0, PropID::FOOD_BOWL)
        .map(|p| p.fill)
        .unwrap_or(-1.0);
    assert!(early > late && late > 0.0);
    assert!(prop(&c, 32.5, PropID::FOOD_BOWL).is_none());
}

#[test]
fn puffs_show_during_the_litter_trip() {
    let c = art_cat(&Activity::litter_trip(), 19.0, None);
    let p = prop(&c, 7.0, PropID::LITTER_PUFFS);
    assert!(p.is_some());
    assert!((p.map(|p| p.fill).unwrap_or(0.0) - 6.0).abs() < 0.2); // seconds into the trip
    assert!(prop(&c, 18.0, PropID::LITTER_PUFFS).is_none());
}

#[test]
fn duck_returns_to_zero() {
    let c = art_cat(&Activity::litter_trip(), 19.0, None);
    let low = c
        .frames()
        .iter()
        .filter(|f| f.t > 4.0 && f.t < 11.0)
        .map(|f| f.pose.duck)
        .reduce(max);
    assert!(low.unwrap_or(0.0) > 0.99);
    assert!(frame_at(&c, 13.5).pose.duck < 0.01);
    assert_eq!(frame_at(&c, 18.0).pose.duck, 0.0);
}

#[test]
fn nap_now_puts_the_bowl_away() {
    // even a requested meal, with no other input
    let mut c = BrainConfig::new();
    c.set_sleep_delay(3600.0);
    let mut cat = TestCat::with(BehaviorCatalog::standard(), c, 10.0, false);
    cat.play(&Activity::eat_meal(), 1.0);
    cat.nap(6.0);
    cat.run(9.0);
    let f = frame_at(&cat, 7.5);
    assert_eq!(f.output.mode, Mode::ASLEEP);
    assert!(!shows(f, PropID::FOOD_BOWL));
}

#[test]
fn typing_during_the_litter_trip_pops_the_cat_up() {
    // Review Focus 1
    let c = art_cat(&Activity::litter_trip(), 9.0, Some(7.0));
    assert!(frame_at(&c, 6.5).pose.duck > 0.9);
    assert!(frame_at(&c, 7.6).pose.duck < 0.05);
    assert!(prop(&c, 7.6, PropID::LITTER_PUFFS).is_none());
}

// MARK: The paper clip

#[test]
fn paper_clip_plays_and_falls_off() {
    let c = art_cat(&Activity::bat_paper_clip(), 16.0, None);
    assert!(prop(&c, 0.5, PropID::PAPER_CLIP).is_none());
    assert!(prop(&c, 4.0, PropID::PAPER_CLIP).is_some());
    assert!(prop(&c, 11.0, PropID::PAPER_CLIP).is_some());
    assert!(prop(&c, 15.5, PropID::PAPER_CLIP).is_none());
}
