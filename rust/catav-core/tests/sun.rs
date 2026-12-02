//! `CatKitTests/SunTests.swift`: sunrise and sunset from the date and a place (NOAA). The time
//! zone's own city (`zoneCoordinates`) is looked up by the Mac shell (phase 3).

use catav_core::behavior::senses::sun::{Sun, SunDay};

#[test]
fn amsterdam_midsummer() {
    let SunDay::Normal { sunrise, sunset } = Sun::day(6, 21, 7200.0, 52.37, 4.90) else {
        panic!("expected a normal day");
    };
    assert!((sunset - f64::from(22 * 3600 + 6 * 60)).abs() <= 180.0);
    assert!((sunrise - f64::from(5 * 3600 + 18 * 60)).abs() <= 180.0);
}

#[test]
fn sydney_midwinter() {
    let SunDay::Normal { sunset, .. } = Sun::day(6, 21, 36000.0, -33.87, 151.21) else {
        panic!("expected a normal day");
    };
    assert!((sunset - f64::from(16 * 3600 + 54 * 60)).abs() <= 180.0);
}

#[test]
fn polar_day_and_night() {
    // Review Focus 2
    assert_eq!(Sun::day(6, 21, 7200.0, 69.65, 18.96), SunDay::PolarDay);
    assert_eq!(Sun::day(12, 21, 3600.0, 69.65, 18.96), SunDay::PolarNight);
}
