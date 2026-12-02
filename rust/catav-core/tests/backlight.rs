//! `CatKitTests/BacklightTests.swift`. `lightingFollowsTheLevelSmoothly`, `lightingSettlesAtZero`
//! and `lightingFadesWithThePropsPopInAndLeave` (`KeyboardBacklightDrawing`) are phase 2.

mod support;

use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::props::{Prop, PropID};
use catav_core::modules::keyboard_backlight::keyboard_backlight_changed::{
    KeyboardBacklight, KeyboardBacklightChanged,
};
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::keyboard_backlight::keyboard_backlight_prop::KeyboardBacklightProp;
use support::frame_at;
use support::test_cat::TestCat;

/// Swift's `facts(mode:brightness:reported:)`; `reported` is `Double??` (`None`: nothing reported).
fn facts(mode: f64, brightness: f64, reported: Option<Option<f64>>) -> BrainFacts {
    let mut c = BrainConfig::new();
    c.modules.set(KeyboardBacklightModule::MODE, mode);
    c.modules
        .set(KeyboardBacklightModule::BRIGHTNESS, brightness);
    let mut f = BrainFacts::new(c, 0.0);
    if let Some(r) = reported {
        f.set_fact(KeyboardBacklight { reported: r });
    }
    f
}

/// `facts()` with Swift's defaults: Sync, 0.6, and `reported` as given.
fn sync(reported: Option<Option<f64>>) -> BrainFacts {
    facts(0.0, 0.6, reported)
}

fn state(f: &BrainFacts) -> Option<f64> {
    KeyboardBacklightProp.state(f, 0.0)
}

#[test]
fn sync_follows_the_mac() {
    assert_eq!(state(&sync(Some(Some(0.5)))), Some(0.5));
    assert_eq!(state(&sync(Some(None))), None);
    assert_eq!(state(&sync(None)), None);
}

#[test]
fn off_shows_nothing() {
    assert_eq!(state(&facts(1.0, 0.6, Some(Some(0.5)))), None);
}

#[test]
fn custom_uses_the_slider() {
    assert_eq!(state(&facts(2.0, 0.3, None)), Some(0.3));
    assert_eq!(state(&facts(2.0, 0.3, Some(Some(0.9)))), Some(0.3));
}

#[test]
fn the_projection_keeps_the_reported_level() {
    let mut cat = TestCat::new();
    cat.send(KeyboardBacklightChanged { level: Some(0.25) }, 0.5);
    cat.run(1.0);
    let last = cat.frames().last().expect("frames");
    assert_eq!(
        last.output
            .props
            .iter()
            .find(|p| p.id == PropID::KEYBOARD_BACKLIGHT)
            .map(|p| p.fill),
        Some(0.25)
    );
}

#[test]
fn a_dark_mac_backlight_is_no_prop() {
    // energy: Sync in daylight shows (and costs) nothing
    assert_eq!(state(&sync(Some(Some(0.0)))), None);
    assert_eq!(state(&sync(Some(Some(0.0005)))), None);
}

#[test]
fn leaving_sync_forgets_the_macs_level() {
    // no flash of an old level when Sync comes back
    let (mut sync, mut off) = (BrainConfig::new(), BrainConfig::new());
    off.modules.set(KeyboardBacklightModule::MODE, 1.0);
    sync.modules.set(KeyboardBacklightModule::MODE, 0.0);
    let mut cat = TestCat::new();
    cat.send(KeyboardBacklightChanged { level: Some(0.8) }, 0.5);
    cat.set(off, 1.0);
    cat.set(sync, 2.0);
    cat.run(2.3);
    let f = frame_at(&cat, 2.2);
    assert!(
        !f.output
            .props
            .iter()
            .any(|p| p.id == PropID::KEYBOARD_BACKLIGHT)
    );
}

#[test]
fn changes_only_past_one_percent() {
    let report = KeyboardBacklightModule::should_report;
    assert!(report(None, Some(0.5))); // the first reading
    assert!(report(Some(None), Some(0.5))); // a backlight appears
    assert!(!report(Some(Some(0.5)), Some(0.505)));
    assert!(report(Some(Some(0.5)), Some(0.52)));
    assert!(report(Some(Some(0.5)), None)); // it disappears
    assert!(!report(Some(None), None));
}

#[test]
fn wants_readings_only_for_sync() {
    let mut s = ModuleSettings::new();
    assert!(KeyboardBacklightModule::wants_readings(&s));
    s.set(KeyboardBacklightModule::MODE, 2.0);
    assert!(!KeyboardBacklightModule::wants_readings(&s));
    s.set(KeyboardBacklightModule::MODE, 0.0);
    s.set_on(ModuleID::KEYBOARD_BACKLIGHT, false);
    assert!(!KeyboardBacklightModule::wants_readings(&s));
}
