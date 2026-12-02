//! `CatKitTests/CalendarTests.swift`.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, CatBrain};
use catav_core::behavior::modes::brain_facts::{BrainFacts, Fact};
use catav_core::behavior::senses::calendar_fact::{CalendarDay, CalendarProjection, Hemisphere};
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::behavior::senses::projection::Projection;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};

fn day_at(month: i64, day: i64, seconds: f64, south: bool) -> CalendarDay {
    let mut f = BrainFacts::new(BrainConfig::new(), 0.0);
    let mut p = CalendarProjection;
    p.receive(&LocalTime::new(month, day, seconds, south), &mut f, 0.0);
    f.fact::<CalendarDay>()
}

fn day(month: i64, day: i64) -> CalendarDay {
    day_at(month, day, 43200.0, false)
}

#[test]
fn calendar_runs_between_reports() {
    let mut facts = BrainFacts::new(BrainConfig::new(), 0.0);
    let mut p = CalendarProjection;
    p.receive(&LocalTime::new(12, 31, 43200.0, false), &mut facts, 10.0);
    let day = facts.fact::<CalendarDay>();
    assert_eq!(day.reported_at, 10.0);
    assert!((day.seconds_into_day_at(10.4) - 43200.4).abs() < 1e-9);
    assert!((day.seconds_into_day_at(10.0) - 43200.0).abs() < 1e-9);
}

#[test]
fn unknown_date_is_not_a_season() {
    // Review Focus 1
    let d = CalendarDay::initial();
    assert!(!d.is_winter());
    assert!(!d.within((12, 1), (1, 15)));
    assert_eq!(d.seconds_until_midnight_ending(12, 31), None);
}

#[test]
fn winter_follows_the_hemisphere() {
    // Review Focus 3
    assert!(day(12, 15).is_winter() && day(1, 10).is_winter() && day(2, 28).is_winter());
    assert!(!day(3, 1).is_winter() && !day(7, 10).is_winter());
    assert!(day_at(7, 10, 43200.0, true).is_winter());
    assert!(!day_at(12, 15, 43200.0, true).is_winter());
}

#[test]
fn windows_wrap_past_new_year() {
    let (from, through) = ((12, 27), (1, 7));
    assert!(day(12, 31).within(from, through));
    assert!(day(1, 7).within(from, through));
    assert!(!day(1, 8).within(from, through));
    assert!(!day(12, 26).within(from, through));
    assert!(day(12, 20).within((12, 20), (12, 26)));
    assert!(day(12, 26).within((12, 20), (12, 26)));
    assert!(!day(12, 27).within((12, 20), (12, 26)));
}

#[test]
fn seconds_to_midnight() {
    assert_eq!(
        day_at(12, 31, 86390.0, false).seconds_until_midnight_ending(12, 31),
        Some(10.0)
    );
    assert_eq!(
        day_at(12, 30, 86390.0, false).seconds_until_midnight_ending(12, 31),
        None
    );
}

#[test]
fn date_jumps_just_update() {
    // Review Focus 5
    let mut brain = CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        BrainConfig::new(),
        1,
        0.0,
        BehaviorCatalog::standard(),
    );
    brain.receive(&LocalTime::new(12, 31, 100.0, false), 1.0);
    brain.receive(&LocalTime::new(1, 2, 100.0, false), 2.0);
    let today = brain.facts().fact::<CalendarDay>();
    assert!(today.month == 1 && today.day == 2);
}

#[test]
fn southern_regions() {
    assert!(Hemisphere::is_southern(Some("AU")));
    assert!(!Hemisphere::is_southern(Some("US")));
    assert!(!Hemisphere::is_southern(None));
}
