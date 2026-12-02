//! `CatKitTests/ChristmasTests.swift`: `ChristmasTests` and `ChristmasMotionTests`.
//! `hatDrawsOverHeadphones` and `hatStaysOverHeadphonesPutOnLater` (`CatRenderer`), `snowFalls`
//! and `nearFlakesNeverReachTheKeyboard` (`FallingSnowDrawing`), `settledSnowGrows` and
//! `settledSnowFadesInWithTheOthers` (`SettledSnowDrawing`) are phase 2.

mod support;

use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::modules::christmas::christmas_module::ChristmasModule;
use support::frame_at;
use support::test_cat::{Frame, TestCat};

fn has(f: &Frame, id: PropID) -> bool {
    f.output.props.iter().any(|p| p.id == id)
}

/// Swift's `config(when:hat:snow:on:)`.
fn config(when: f64, hat: bool, snow: bool, on: bool) -> BrainConfig {
    let mut c = BrainConfig::new();
    c.modules.set(ChristmasModule::WHEN, when);
    c.modules.set(ChristmasModule::HAT, hat);
    c.modules.set(ChristmasModule::SNOW, snow);
    c.modules.set_on(ModuleID::CHRISTMAS, on);
    c
}

/// `config()` with Swift's defaults.
fn standard_config() -> BrainConfig {
    config(0.0, true, true, true)
}

/// Swift's `cat(_:month:day:fps:)`: a date (if any) reported at noon at time 0.
fn cat(c: BrainConfig, month: Option<i64>, day: i64, fps: f64) -> TestCat {
    let mut cat = TestCat::with(BehaviorCatalog::standard(), c, fps, false);
    if let Some(month) = month {
        cat.send(LocalTime::new(month, day, 43200.0, false), 0.0);
    }
    cat
}

/// `cat()` on Christmas Eve, at 10 fps.
fn eve_cat(c: BrainConfig) -> TestCat {
    cat(c, Some(12), 24, 10.0)
}

#[test]
fn window_and_switches_show_and_hide() {
    // Review Focus 1
    let mut eve = eve_cat(BrainConfig::new());
    eve.run(1.0);
    let f = frame_at(&eve, 0.5);
    assert!(
        has(f, PropID::SANTA_HAT) && has(f, PropID::FALLING_SNOW) && has(f, PropID::SETTLED_SNOW)
    );
    let mut after = cat(BrainConfig::new(), Some(12), 27, 10.0);
    after.run(1.0);
    let f = frame_at(&after, 0.5);
    assert!(!has(f, PropID::SANTA_HAT) && !has(f, PropID::FALLING_SNOW));
    let mut no_snow = eve_cat(config(0.0, true, false, true));
    no_snow.run(1.0);
    let f = frame_at(&no_snow, 0.5);
    assert!(has(f, PropID::SANTA_HAT) && !has(f, PropID::FALLING_SNOW));
    let mut no_hat = eve_cat(config(0.0, false, true, true));
    no_hat.run(1.0);
    let f = frame_at(&no_hat, 0.5);
    assert!(!has(f, PropID::SANTA_HAT) && has(f, PropID::FALLING_SNOW));
    let mut toggled = eve_cat(BrainConfig::new());
    toggled.set(config(0.0, true, true, false), 1.0);
    toggled.set(standard_config(), 2.0);
    toggled.run(2.5);
    assert!(!has(frame_at(&toggled, 1.5), PropID::SANTA_HAT));
    assert!(has(frame_at(&toggled, 2.3), PropID::SANTA_HAT));
}

#[test]
fn season_choices() {
    let mut dec5 = cat(BrainConfig::new(), Some(12), 5, 10.0);
    dec5.run(1.0);
    assert!(!has(frame_at(&dec5, 0.5), PropID::SANTA_HAT));
    let mut season = cat(config(1.0, true, true, true), Some(12), 5, 10.0);
    season.run(1.0);
    assert!(has(frame_at(&season, 0.5), PropID::SANTA_HAT));
    let mut july = cat(config(2.0, true, true, true), Some(7), 4, 10.0);
    july.run(1.0);
    assert!(has(frame_at(&july, 0.5), PropID::SANTA_HAT));
}

#[test]
fn always_needs_no_date() {
    // Review Focus 2
    let mut always = cat(config(2.0, true, true, true), None, 24, 10.0);
    always.run(1.0);
    assert!(has(frame_at(&always, 0.5), PropID::SANTA_HAT));
    let mut around = cat(BrainConfig::new(), None, 24, 10.0);
    around.run(1.0);
    assert!(!has(frame_at(&around, 0.5), PropID::SANTA_HAT));
}

#[test]
fn ear_snow_builds_and_resets() {
    let mut c = cat(config(2.0, true, true, true), None, 24, 5.0);
    c.run(610.0);
    let fill = |t: f64| {
        frame_at(&c, t)
            .output
            .props
            .iter()
            .find(|p| p.id == PropID::SETTLED_SNOW)
            .map(|p| p.fill)
            .unwrap_or(-1.0)
    };
    assert!((fill(300.0) - 0.5).abs() < 0.01);
    assert!(fill(590.0) > 0.97);
    assert!(fill(605.0) < 0.05);
}

// MARK: ChristmasMotionTests

/// Two identical cats, one with snow: any head tilt difference is the shake-off.
fn tilt_difference(typing: bool, type_from: f64, groom_at: Option<f64>) -> Vec<(f64, f64)> {
    let cat = |snow: bool| {
        let mut c = BrainConfig::new();
        c.set_sleep_delay(900.0);
        c.modules.set(ChristmasModule::WHEN, 2.0);
        c.modules.set(ChristmasModule::SNOW, snow);
        let mut cat = TestCat::with(BehaviorCatalog::standard(), c, 10.0, false);
        if typing {
            cat.r#type("merry christmas and a happy new year", type_from, 0.25);
        }
        if let Some(groom_at) = groom_at {
            cat.play(&Activity::groom(), groom_at);
        }
        cat.run(602.0);
        cat
    };
    let (a, b) = (cat(true), cat(false));
    a.frames()
        .iter()
        .zip(b.frames())
        .map(|(x, y)| (x.t, x.pose.head_tilt - y.pose.head_tilt))
        .collect()
}

#[test]
fn shake_off_only_when_resting() {
    // Review Focus 4
    let resting: Vec<_> = tilt_difference(false, 595.0, None)
        .into_iter()
        .filter(|(t, _)| *t >= 600.0 && *t <= 600.7)
        .collect();
    assert!(resting.iter().any(|(_, d)| d.abs() > 0.08));
    let typing: Vec<_> = tilt_difference(true, 595.0, None)
        .into_iter()
        .filter(|(t, _)| *t >= 600.0 && *t <= 601.0)
        .collect();
    assert!(typing.iter().all(|(_, d)| d.abs() < 0.03));
}

#[test]
fn typing_stops_a_shake_already_running() {
    let d: Vec<_> = tilt_difference(true, 600.1, None)
        .into_iter()
        .filter(|(t, _)| *t >= 600.3 && *t <= 601.0)
        .collect();
    assert!(d.iter().all(|(_, d)| d.abs() < 0.01));
}

#[test]
fn no_shake_over_another_clip() {
    // grooming at the reset: the snow just slides off
    let d: Vec<_> = tilt_difference(false, 595.0, Some(599.0))
        .into_iter()
        .filter(|(t, _)| *t >= 600.0 && *t <= 600.7)
        .collect();
    assert!(d.iter().all(|(_, d)| d.abs() < 0.01));
}

#[test]
fn caps_shrink_during_the_shake() {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(900.0);
    c.modules.set(ChristmasModule::WHEN, 2.0);
    let mut cat = TestCat::with(BehaviorCatalog::standard(), c, 20.0, false);
    cat.run(601.5);
    let fill = |t: f64| {
        frame_at(&cat, t)
            .pose
            .props
            .iter()
            .find(|p| p.id == PropID::SETTLED_SNOW)
            .map(|p| p.fill)
            .unwrap_or(-1.0)
    };
    assert!(fill(600.1) > 0.5); // still mostly there as the head starts to shake
    assert!(fill(600.25) < fill(600.1)); // shrinking with it
    assert!(fill(600.8) < 0.01); // gone once the shake is over
}
