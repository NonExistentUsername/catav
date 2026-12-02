//! `CatKitTests/NewYearTests.swift`: `NewYearWindowTests`, `GarlandTests`, `HolidayScarfTests`,
//! `FireworksTests` and `MidnightTests`. `garlandFollowsTheKeyboard` (`GarlandDrawing`) and
//! `scarfStandsInForABowTie` (`CatRenderer`) are phase 2; so is the `CountdownDrawing` half of
//! `countdownLightsZeroThenOne` (which key lights), whose prop state half is ported.

mod support;

use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::brain_facts::{BrainFacts, Fact};
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::{Prop, PropID};
use catav_core::behavior::senses::calendar_fact::CalendarDay;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::modules::new_year::countdown::Countdown;
use catav_core::modules::new_year::fireworks::Fireworks;
use catav_core::modules::new_year::fireworks_schedule::{Burst, FireworksSchedule};
use catav_core::modules::new_year::garland::Garland;
use catav_core::modules::new_year::garland_lights::GarlandLights;
use catav_core::modules::new_year::holiday_scarf::HolidayScarf;
use catav_core::modules::new_year::new_year_clock::NewYearClock;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use std::collections::BTreeSet;
use support::frame_at;
use support::test_cat::TestCat;

/// Facts on a date at a time of day (reported at brain time `at`), with New Year's options.
/// Swift's `newYearFacts(month:day:time:at:when:configure:)`.
fn new_year_facts_with(
    month: Option<i64>,
    day: i64,
    time: f64,
    at: f64,
    when: f64,
    configure: impl Fn(&mut BrainConfig),
) -> BrainFacts {
    let mut c = BrainConfig::new();
    c.modules.set(NewYearModule::WHEN, when);
    configure(&mut c);
    let mut f = BrainFacts::new(c, 0.0);
    if let Some(month) = month {
        f.set_fact(CalendarDay {
            known: true,
            month,
            day,
            seconds_into_day: time,
            southern: false,
            reported_at: at,
            ..CalendarDay::initial()
        });
    }
    f
}

/// `newYearFacts(month:day:time:)` with Swift's other defaults (`at: 0`, `when: 0`).
fn facts_at(month: i64, day: i64, time: f64) -> BrainFacts {
    new_year_facts_with(Some(month), day, time, 0.0, 0.0, |_| {})
}

/// `newYearFacts(month:day:)` at noon.
fn facts_on(month: i64, day: i64) -> BrainFacts {
    facts_at(month, day, 43200.0)
}

/// `newYearFacts(month:day:) { … }` at noon.
fn facts_on_with(month: i64, day: i64, configure: impl Fn(&mut BrainConfig)) -> BrainFacts {
    new_year_facts_with(Some(month), day, 43200.0, 0.0, 0.0, configure)
}

// MARK: NewYearWindowTests

#[test]
fn decoration_windows() {
    let on = |m: i64, d: i64, w: f64| {
        NewYearModule::decorated(&new_year_facts_with(Some(m), d, 43200.0, 0.0, w, |_| {}))
    };
    assert!(!on(12, 26, 0.0));
    assert!(on(12, 27, 0.0));
    assert!(on(1, 7, 0.0));
    assert!(!on(1, 8, 0.0));
    assert!(on(12, 1, 1.0));
    assert!(on(1, 15, 1.0));
    assert!(!on(1, 16, 1.0));
    assert!(NewYearModule::decorated(&new_year_facts_with(
        None,
        1,
        43200.0,
        0.0,
        2.0,
        |_| {}
    )));
    assert!(!NewYearModule::decorated(&new_year_facts_with(
        None,
        1,
        43200.0,
        0.0,
        0.0,
        |_| {}
    )));
}

#[test]
fn fireworks_evening() {
    let s = |m: i64, d: i64, time: f64, w: f64| {
        NewYearClock::seconds_from_midnight(
            &new_year_facts_with(Some(m), d, time, 0.0, w, |_| {}),
            0.0,
        )
    };
    assert_eq!(s(12, 31, 17.0 * 3600.0 + 3599.0, 0.0), None);
    assert_eq!(s(12, 31, 18.0 * 3600.0, 0.0), Some(-21600.0));
    assert_eq!(s(12, 31, 86390.0, 0.0), Some(-10.0));
    assert_eq!(s(1, 1, 5.0, 0.0), Some(5.0));
    assert_eq!(s(1, 1, 1801.0, 0.0), None);
    assert_eq!(s(6, 3, 21.0 * 3600.0, 2.0), Some(-10800.0));
    assert_eq!(s(6, 4, 600.0, 2.0), Some(600.0));
    assert_eq!(s(12, 30, 21.0 * 3600.0, 1.0), None);
    assert_eq!(s(12, 31, 21.0 * 3600.0, 1.0), Some(-10800.0));
    let off = NewYearClock::seconds_from_midnight(
        &new_year_facts_with(Some(12), 31, 80000.0, 0.0, 0.0, |c| {
            c.modules.set(NewYearModule::FIREWORKS, false)
        }),
        0.0,
    );
    assert_eq!(off, None);
    let module_off = NewYearClock::seconds_from_midnight(
        &new_year_facts_with(Some(12), 31, 80000.0, 0.0, 0.0, |c| {
            c.modules.set_on(ModuleID::NEW_YEAR, false)
        }),
        0.0,
    );
    assert_eq!(module_off, None);
}

#[test]
fn across_the_day_change() {
    let f = new_year_facts_with(Some(12), 31, 86399.8, 10.0, 0.0, |_| {});
    let s = NewYearClock::seconds_from_midnight(&f, 10.4).unwrap_or(-1.0);
    assert!((s - 0.2).abs() < 1e-9);
}

// MARK: GarlandTests

fn b(mode: i64, bulb: i64, t: f64) -> f64 {
    GarlandLights::brightness(mode, bulb, 60, t)
}

/// Swift's `stride(from: 0.0, to: end, by: step)`: `start + k * step` while below `end`.
fn stride(end: f64, step: f64) -> Vec<f64> {
    (0..)
        .map(|k| k as f64 * step)
        .take_while(|t| *t < end)
        .collect()
}

#[test]
fn steady_is_constant() {
    for t in stride(20.0, 0.37) {
        for i in [0, 7, 59] {
            assert_eq!(b(1, i, t), 1.0);
        }
    }
}

#[test]
fn chase_steps_one_bulb_every_300ms() {
    assert_eq!(b(4, 0, 0.05), 1.0);
    assert!(b(4, 1, 0.05) < 0.5);
    assert_eq!(b(4, 1, 0.35), 1.0);
    assert!(b(4, 0, 0.35) < 0.5);
    assert_eq!(b(4, 3, 0.05), 1.0); // one in three
}

#[test]
fn alternating_swaps_every_600ms() {
    assert!(b(6, 0, 0.1) == 1.0 && b(6, 1, 0.1) < 0.5);
    assert!(b(6, 1, 0.7) == 1.0 && b(6, 0, 0.7) < 0.5);
}

#[test]
fn slow_fade_breathes_together() {
    let mut seen: BTreeSet<i64> = BTreeSet::new();
    for t in stride(4.0, 0.25) {
        assert_eq!(b(3, 0, t), b(3, 31, t));
        seen.insert((b(3, 0, t) * 10.0) as i64);
    }
    assert!(seen.len() >= 5);
}

#[test]
fn modes_stay_in_range() {
    for m in 0..=7 {
        for i in 0..60 {
            for t in stride(61.0, 0.53) {
                let v = b(m, i, t);
                assert!((0.15..=1.0).contains(&v), "mode {m} bulb {i} t {t}: {v}");
            }
        }
    }
}

#[test]
fn combination_changes_every_30s() {
    // In each 30 s block it follows one of the seven modes, and the next block another one.
    let first: Vec<f64> = (0..60).map(|i| b(0, i, 10.0)).collect();
    let first_steady: Vec<f64> = (0..60).map(|i| b(1, i, 10.0)).collect();
    assert_eq!(first, first_steady);
    let second: Vec<f64> = (0..60).map(|i| b(0, i, 40.0)).collect();
    let second_twinkle: Vec<f64> = (0..60).map(|i| b(2, i, 40.0)).collect();
    assert_eq!(second, second_twinkle);
}

#[test]
fn garland_shows_in_window_and_hides_with_its_toggle() {
    let has = |f: &BrainFacts| Garland.state(f, 0.0).is_some();
    assert!(has(&facts_on(12, 28)));
    assert!(!has(&facts_on(12, 20)));
    assert!(!has(&facts_on_with(12, 28, |c| c
        .modules
        .set(NewYearModule::GARLANDS, false))));
    let v = Garland.variant(
        &facts_on_with(12, 28, |c| {
            c.modules.set(NewYearModule::COLORS, 4.0);
            c.modules.set(NewYearModule::LIGHT_MODE, 6.0);
        }),
        0.0,
    );
    assert_eq!(v, 46);
}

// MARK: HolidayScarfTests

#[test]
fn scarf_in_window_and_toggle() {
    let has = |f: &BrainFacts| HolidayScarf.state(f, 0.0).is_some();
    assert!(has(&facts_on(1, 3)));
    assert!(!has(&facts_on(1, 9)));
    assert!(!has(&facts_on_with(1, 3, |c| c
        .modules
        .set(NewYearModule::SCARF, false))));
}

// MARK: FireworksTests

#[test]
fn no_fireworks_before_18() {
    let night = FireworksSchedule::night(1231);
    assert!(night.first().expect("bursts").time >= -21600.0);
    assert!(night.last().expect("bursts").time <= 1800.0);
    assert_eq!(
        Fireworks.state(&facts_at(12, 31, 17.0 * 3600.0 + 3599.0), 0.0),
        None
    );
}

#[test]
fn finale_at_midnight() {
    let night = FireworksSchedule::night(1231);
    assert_eq!(
        night
            .iter()
            .filter(|b| b.time >= 0.0 && b.time <= 10.0)
            .count(),
        12
    );
    assert!(
        night
            .iter()
            .filter(|b| b.time >= -10.0 && b.time < 0.0)
            .count()
            <= 2
    );
    // about one a minute from 18:00
    assert!(night.iter().filter(|b| b.time < -30.0).count() > 200);
    assert!(night.windows(2).all(|w| w[0].time <= w[1].time));
}

#[test]
fn schedule_is_the_same_each_run() {
    let times = |seed: u64| -> Vec<f64> {
        FireworksSchedule::night(seed)
            .iter()
            .map(|b| b.time)
            .collect()
    };
    assert_eq!(times(1231), times(1231));
    assert_ne!(times(1231), times(603));
}

#[test]
fn fireworks_prop_only_that_evening() {
    assert_eq!(Fireworks.state(&facts_at(12, 30, 72000.0), 0.0), None);
    // 20:00 is 2 h after 18:00
    assert_eq!(
        Fireworks.state(&facts_at(12, 31, 72000.0), 0.0),
        Some(7200.0)
    );
}

/// A cat on Dec 31 at 20:00 (awake for long), and the first burst after it.
fn evening(typing: bool) -> (TestCat, Burst, f64) {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(3600.0);
    let mut cat = TestCat::with(BehaviorCatalog::standard(), c, 10.0, false);
    cat.send(LocalTime::new(12, 31, 72000.0, false), 0.0);
    let burst = *FireworksSchedule::night(1231)
        .iter()
        .find(|b| b.time > -14400.0 + 5.0)
        .expect("a burst after 20:00");
    let at = burst.time + 14400.0;
    if typing {
        cat.r#type(&"happy new year ".repeat(20), at - 6.0, 0.2);
    }
    cat.run(at + 2.0);
    (cat, burst, at)
}

fn gestures_between(cat: &TestCat, from: f64, to: f64, inclusive: bool) -> Vec<Gesture> {
    cat.frames()
        .iter()
        .filter(|f| {
            if inclusive {
                f.t >= from && f.t <= to
            } else {
                f.t > from && f.t < to
            }
        })
        .flat_map(|f| f.output.gestures.iter().cloned())
        .collect()
}

#[test]
fn cat_glances_at_a_burst() {
    let (cat, burst, at) = evening(false);
    let glances = gestures_between(&cat, at - 0.05, at + 0.6, true);
    let expected = if burst.right {
        Gesture::glance_up_right()
    } else {
        Gesture::glance_up_left()
    };
    assert_eq!(glances, vec![expected]);
    let before = gestures_between(&cat, at - 3.0, at - 0.05, false);
    assert!(
        !before.contains(&Gesture::glance_up_left())
            && !before.contains(&Gesture::glance_up_right())
    );
}

#[test]
fn no_glance_while_typing() {
    // Review Focus 2
    let (cat, _, at) = evening(true);
    let all = gestures_between(&cat, at - 0.05, at + 1.0, true);
    assert!(
        !all.contains(&Gesture::glance_up_left()) && !all.contains(&Gesture::glance_up_right())
    );
}

// MARK: MidnightTests

/// The prop state half of `countdownLightsZeroThenOne` (its `CountdownDrawing` half is phase 2).
#[test]
fn countdown_lights_zero_then_one() {
    assert_eq!(
        Countdown.state(&facts_at(12, 31, 86390.0), 0.0),
        Some(-10.0)
    );
    assert_eq!(Countdown.state(&facts_at(1, 1, 0.0), 0.0), None);
    assert_eq!(Countdown.state(&facts_at(12, 31, 86380.0), 0.0), None);
}

/// A cat whose clock reads `before` seconds to midnight on Dec 31 at brain time 0.
fn night_with(before: f64, sleep_delay: f64, configure: impl Fn(&mut TestCat)) -> TestCat {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(sleep_delay);
    let mut cat = TestCat::with(BehaviorCatalog::standard(), c, 5.0, false);
    cat.send(LocalTime::new(12, 31, 86400.0 - before, false), 0.0);
    configure(&mut cat);
    cat.run(before + 70.0);
    cat
}

/// `night { … }` with Swift's defaults (`before: 100`, `sleepDelay: 30`).
fn night(configure: impl Fn(&mut TestCat)) -> TestCat {
    night_with(100.0, 30.0, configure)
}

/// The mode `s` seconds after midnight (`before: 100`).
fn mode(cat: &TestCat, at_midnight_plus: f64) -> Mode {
    frame_at(cat, 100.0 + at_midnight_plus).output.mode
}

fn sparkler_start(cat: &TestCat) -> Option<f64> {
    cat.frames()
        .iter()
        .find(|f| f.output.started_activity == Some(Activity::hold_sparkler()))
        .map(|f| f.t)
}

#[test]
fn sleeping_cat_wakes_for_midnight() {
    // Review Focus 1
    let cat = night(|_| {});
    assert_eq!(mode(&cat, -40.0), Mode::ASLEEP);
    assert_eq!(mode(&cat, -28.0), Mode::NEW_YEARS_EVE);
    let start = sparkler_start(&cat).unwrap_or(-1.0);
    assert!((100.0..101.0).contains(&start));
    assert_ne!(mode(&cat, 62.0), Mode::NEW_YEARS_EVE);
}

#[test]
fn nap_now_sleeps_through_it() {
    let cat = night(|c| c.nap(5.0));
    assert_eq!(mode(&cat, -28.0), Mode::ASLEEP);
    assert_eq!(mode(&cat, 5.0), Mode::ASLEEP);
    assert_eq!(sparkler_start(&cat), None);
}

#[test]
fn typing_outranks_the_mood() {
    // Review Focus 2
    // s −40 … +50ish
    let cat = night(|c| c.r#type(&"auld lang syne ".repeat(30), 60.0, 0.2));
    let typing_ends = 60.0 + (30 * 15) as f64 * 0.2 - 100.0; // seconds from midnight
    assert_eq!(mode(&cat, -20.0), Mode::TYPING);
    assert_eq!(mode(&cat, 5.0), Mode::TYPING);
    let start = sparkler_start(&cat).map(|s| s - 100.0);
    if typing_ends < 50.0 {
        assert!(start.unwrap_or(-1.0) >= typing_ends);
    } else {
        assert_eq!(start, None);
    }
}

#[test]
fn typing_puts_the_sparkler_away() {
    // keys from 00:00:03
    let cat = night(|c| c.r#type(&"x".repeat(40), 103.0, 0.2));
    let f = frame_at(&cat, 105.0);
    assert_eq!(f.output.mode, Mode::TYPING);
    assert!(!f.output.props.iter().any(|p| p.id == PropID::SPARKLER));
}

#[test]
fn nap_now_puts_the_sparkler_away() {
    let cat = night(|c| c.nap(103.0));
    let f = frame_at(&cat, 105.0);
    assert_eq!(f.output.mode, Mode::ASLEEP);
    assert!(!f.output.props.iter().any(|p| p.id == PropID::SPARKLER));
}

#[test]
fn always_keeps_one_show_across_the_month_turn() {
    let before = NewYearClock::evening(
        &new_year_facts_with(Some(2), 28, 86399.8, 0.0, 2.0, |_| {}),
        0.4,
    );
    let after = NewYearClock::evening(&new_year_facts_with(Some(3), 1, 0.2, 0.0, 2.0, |_| {}), 0.0);
    assert_eq!(before.map(|e| e.1), after.map(|e| e.1));
    let mut c = BrainConfig::new();
    c.set_sleep_delay(900.0);
    c.modules.set(NewYearModule::WHEN, 2.0);
    let mut cat = TestCat::with(BehaviorCatalog::standard(), c, 5.0, false);
    cat.send(LocalTime::new(2, 28, 86400.0 - 5.0, false), 0.0);
    cat.send(LocalTime::new(3, 1, 0.2, false), 5.2);
    cat.run(40.0);
    assert_eq!(
        cat.frames()
            .iter()
            .filter(|f| f.output.started_activity == Some(Activity::hold_sparkler()))
            .count(),
        1
    );
}

#[test]
fn fireworks_and_countdown_show_while_typing() {
    // scenery always plays
    let cat = night(|c| c.r#type(&"x".repeat(200), 80.0, 0.2));
    let f = frame_at(&cat, 95.0);
    assert_eq!(f.output.mode, Mode::TYPING);
    assert!(f.output.props.iter().any(|p| p.id == PropID::COUNTDOWN));
    assert!(f.output.props.iter().any(|p| p.id == PropID::FIREWORKS));
}

#[test]
fn garland_never_recurses_forever() {
    // Combination mode used to recurse forever for t < 0 (Swift's `%` keeps the dividend's sign).
    for &t in &[-60.0, -1.0, 0.0, 1e7] {
        for bulb in 0..8 {
            let v = GarlandLights::brightness(0, bulb, 60, t);
            assert!((0.0..=1.0).contains(&v), "t {t} bulb {bulb}: {v}");
        }
    }
    // For t >= 0 it equals the old code: sub = 1 + floor(t/30) % 7.
    for &t in &[0.0, 29.9, 30.0, 95.0, 210.0, 1e7] {
        for bulb in 0..8 {
            let sub = 1 + ((t / 30.0_f64).floor() as i64) % 7;
            assert_eq!(
                GarlandLights::brightness(0, bulb, 60, t),
                GarlandLights::brightness(sub, bulb, 60, t)
            );
        }
    }
}
