//! `CatKitTests/NightTests.swift`. `rendererDimsButEyesAndLitKeysStay` (`CatRenderer`) is phase 2.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, CatBrain};
use catav_core::behavior::module::BehaviorModule;
use catav_core::behavior::module_settings::{ModuleSettings, SettingKind};
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::behavior::senses::sun::{Sun, SunDay};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::night_eyes::night_eyes_module::NightEyesModule;
use catav_core::modules::night_eyes::night_fact::Night;

/// Night eyes: dark from sunset to sunrise where the Mac is, or where the person said.
fn amsterdam(seconds: f64) -> LocalTime {
    LocalTime {
        utc_offset: 7200.0,
        zone_latitude: Some(52.37),
        zone_longitude: Some(4.90),
        daylight_saving: true,
        ..LocalTime::new(6, 21, seconds, false)
    }
}

fn night_with(time: LocalTime, change: impl Fn(&mut BrainConfig)) -> f64 {
    let mut c = BrainConfig::new();
    change(&mut c);
    let mut b = CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        c,
        1,
        0.0,
        BehaviorCatalog::standard(),
    );
    b.receive(&time, 0.0);
    let _ = b.tick(0.1);
    b.facts().fact::<Night>().amount
}

fn night(time: LocalTime) -> f64 {
    night_with(time, |_| {})
}

#[test]
fn daylight_is_zero_midnight_is_one() {
    assert_eq!(night(amsterdam(12.0 * 3600.0)), 0.0);
    assert_eq!(night(amsterdam(1.0 * 3600.0)), 1.0);
}

#[test]
fn the_ramp_centres_on_sunset() {
    let SunDay::Normal { sunset, .. } = Sun::day(6, 21, 7200.0, 52.37, 4.90) else {
        panic!("no sunset");
    };
    assert!((night(amsterdam(sunset)) - 0.5).abs() <= 0.05);
}

#[test]
fn a_set_location_wins() {
    // 18:00 in Amsterdam is still day there, but night in Sydney (dark from 08:54 to 23:00 Amsterdam time).
    assert_eq!(night(amsterdam(18.0 * 3600.0)), 0.0);
    let sydney = night_with(amsterdam(18.0 * 3600.0), |c| {
        c.modules.set(NightEyesModule::LOCATED, true);
        c.modules.set(NightEyesModule::LATITUDE, -33.87);
        c.modules.set(NightEyesModule::LONGITUDE, 151.21);
    });
    assert_eq!(sydney, 1.0);
}

#[test]
fn always_is_night() {
    let n = night_with(amsterdam(12.0 * 3600.0), |c| {
        c.modules.set(NightEyesModule::WHEN, 1.0)
    });
    assert_eq!(n, 1.0);
}

/// Clear forgets the place itself, not only the switch (it's stored with the settings).
#[test]
fn clear_forgets_the_location() {
    let spec = NightEyesModule
        .settings()
        .into_iter()
        .find(|s| matches!(s.kind, SettingKind::Location { .. }))
        .expect("a location option");
    let mut m = ModuleSettings::new();
    m.set(NightEyesModule::LOCATED, true);
    m.set(NightEyesModule::LATITUDE, 52.4);
    m.set(NightEyesModule::LONGITUDE, 4.9);
    m.clear_location(&spec);
    assert!(!m.get(NightEyesModule::LOCATED));
    assert_eq!(m.get(NightEyesModule::LATITUDE), 0.0);
    assert_eq!(m.get(NightEyesModule::LONGITUDE), 0.0);
}
