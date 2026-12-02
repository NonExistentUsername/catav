//! `CatKitTests/BatteryTests.swift`.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::PropID;
use catav_core::modules::battery::battery_fact::BatteryChanged;
use std::collections::BTreeSet;
use support::frame_at;
use support::test_cat::TestCat;

/// Battery: droops when low, flops when nearly empty, perks up when plugged in.
fn cat() -> TestCat {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(900.0);
    c.modules.set_on(ModuleID::ROUTINES, false);
    TestCat::with(BehaviorCatalog::standard(), c, 10.0, false)
}

fn modes(c: &TestCat, from: f64, to: f64) -> BTreeSet<Mode> {
    c.frames()
        .iter()
        .filter(|f| f.t >= from && f.t <= to)
        .map(|f| f.output.mode)
        .collect()
}

fn battery(level: Option<f64>, charging: bool) -> BatteryChanged {
    BatteryChanged { level, charging }
}

#[test]
fn low_battery_droops() {
    let mut c = cat();
    c.send(battery(Some(0.15), false), 1.0);
    c.r#type("hello", 5.0, 0.2);
    c.run(7.0);
    assert_eq!(modes(&c, 2.0, 4.5), BTreeSet::from([Mode::BATTERY_LOW]));
    assert!(modes(&c, 5.2, 5.8).contains(&Mode::TYPING));
}

#[test]
fn nearly_empty_flops_while_idle() {
    let mut c = cat();
    c.send(battery(Some(0.07), false), 1.0);
    c.run(4.0);
    assert_eq!(modes(&c, 2.0, 4.0), BTreeSet::from([Mode::BATTERY_FLAT]));
}

#[test]
fn plugging_in_perks_up() {
    let mut c = cat();
    c.send(battery(Some(0.15), false), 1.0);
    c.send(battery(Some(0.15), true), 3.0);
    c.run(6.0);
    assert_eq!(
        c.frames()
            .iter()
            .filter(|f| f.output.gestures.contains(&Gesture::perk_up()))
            .count(),
        1
    );
    let bolt = |t: f64| {
        frame_at(&c, t)
            .output
            .props
            .iter()
            .any(|p| p.id == PropID::CHARGING_BOLT)
    };
    assert!(bolt(4.0));
    assert!(!bolt(5.6));
    // charging: no droop
    assert!(!modes(&c, 3.5, 6.0).contains(&Mode::BATTERY_LOW));
}

#[test]
fn no_battery_no_mood() {
    // Review Focus 3
    let mut c = cat();
    c.send(battery(None, true), 1.0);
    c.send(battery(None, false), 2.0);
    c.run(4.0);
    let seen = modes(&c, 0.0, 4.0);
    assert!(!seen.contains(&Mode::BATTERY_LOW) && !seen.contains(&Mode::BATTERY_FLAT));
    assert!(
        c.frames()
            .iter()
            .all(|f| !f.output.gestures.contains(&Gesture::perk_up()))
    );
}

/// The first reading on the charger (the app launching, the feature turned on) is no plug-in.
#[test]
fn a_first_reading_on_the_charger_is_no_plug_in() {
    let mut c = cat();
    c.send(battery(Some(0.8), true), 1.0);
    c.run(4.0);
    assert!(
        c.frames()
            .iter()
            .all(|f| !f.output.gestures.contains(&Gesture::perk_up()))
    );
    assert!(
        c.frames()
            .iter()
            .all(|f| !f.output.props.iter().any(|p| p.id == PropID::CHARGING_BOLT))
    );
}
