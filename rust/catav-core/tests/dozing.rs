//! `CatKitTests/DozingTests.swift`.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::senses::stimulus::{BedtimeChanged, SecureInputChanged};
use catav_core::modules::dozing::dozing_module::DozingModule;
use std::ops::RangeInclusive;
use support::test_cat::TestCat;

/// A cat that nods off after `after` seconds of typing, typing 4 keys a second over `spans`.
fn cat_with(
    after: f64,
    spans: &[RangeInclusive<f64>],
    end: f64,
    configure: impl FnOnce(&mut TestCat),
) -> TestCat {
    let mut c = BrainConfig::new();
    c.modules.set(DozingModule::AFTER, after);
    c.set_break_reminder(None);
    let mut cat = TestCat::with(BehaviorCatalog::standard(), c, 5.0, false);
    for s in spans {
        let n = ((s.end() - s.start()) / 0.25) as usize;
        cat.r#type(&"a".repeat(n), *s.start(), 0.25);
    }
    configure(&mut cat);
    cat.run(end);
    cat
}

/// `cat(spans:until:)` with Swift's defaults: nods off after 1200 s, nothing else configured.
fn cat(spans: &[RangeInclusive<f64>], end: f64) -> TestCat {
    cat_with(1200.0, spans, end, |_| {})
}

fn dozing(cat: &TestCat, range: RangeInclusive<f64>) -> bool {
    cat.frames()
        .iter()
        .any(|f| range.contains(&f.t) && f.output.mode == Mode::DOZING_AT_KEYS)
}

#[test]
fn no_doze_before_the_stretch() {
    let c = cat(&[0.0..=1190.0], 1190.0);
    assert!(!dozing(&c, 0.0..=1190.0));
}

#[test]
fn nods_off_after_the_stretch() {
    let c = cat(&[0.0..=1230.0], 1230.0);
    assert!(!dozing(&c, 0.0..=1199.0));
    assert!(dozing(&c, 1200.0..=1202.0));
}

#[test]
fn wakes_now_and_then_and_nods_off_again() {
    let c = cat(&[0.0..=1600.0], 1600.0);
    let f = c.frames();
    let e1 = f
        .iter()
        .position(|x| x.output.mode == Mode::DOZING_AT_KEYS)
        .expect("never dozed");
    let x1 = e1
        + f[e1..]
            .iter()
            .position(|x| x.output.mode != Mode::DOZING_AT_KEYS)
            .expect("never woke");
    assert!(f[x1].t - f[e1].t <= 41.0);
    assert_eq!(f[x1].output.mode, Mode::TYPING);
    assert!(
        f[x1..]
            .iter()
            .any(|x| x.output.mode == Mode::DOZING_AT_KEYS)
    );
}

#[test]
fn caught_napping_when_typing_stops() {
    let c = cat(&[0.0..=1210.0], 1214.0);
    let gestures: Vec<Gesture> = c
        .frames()
        .iter()
        .filter(|f| f.t > 1210.0 && f.t < 1213.0)
        .flat_map(|f| f.output.gestures.iter().cloned())
        .collect();
    assert!(gestures.contains(&Gesture::caught_napping()));
    assert_ne!(
        c.frames().last().expect("frames").output.mode,
        Mode::DOZING_AT_KEYS
    );
}

#[test]
fn paws_keep_typing() {
    let c = cat(&[0.0..=1215.0], 1215.0);
    let commands = |r: RangeInclusive<f64>| -> usize {
        c.frames()
            .iter()
            .filter(|f| r.contains(&f.t))
            .map(|f| f.output.paw_commands.len())
            .sum()
    };
    assert!(dozing(&c, 1204.0..=1208.0));
    assert_eq!(commands(1204.0..=1208.0), commands(1004.0..=1008.0));
    assert!(commands(1204.0..=1208.0) > 0);
}

#[test]
fn a_short_pause_keeps_the_stretch() {
    let c = cat(&[0.0..=700.0, 800.0..=1230.0], 1230.0);
    assert!(dozing(&c, 1200.0..=1202.0));
}

#[test]
fn a_long_pause_starts_over() {
    let c = cat(&[0.0..=700.0, 830.0..=1300.0], 1300.0);
    assert!(!dozing(&c, 0.0..=1300.0));
}

#[test]
fn bedtime_halves_the_stretch() {
    let c = cat_with(1200.0, &[0.0..=640.0], 640.0, |c| {
        c.send(BedtimeChanged { on: true }, 0.0)
    });
    assert!(dozing(&c, 600.0..=602.0));
}

#[test]
fn a_short_pause_mid_doze_wakes_it_for_a_while() {
    // a thinking pause: woken, then alert 1–3 min
    let c = cat(&[0.0..=1205.0, 1206.75..=1300.0], 1300.0);
    assert!(dozing(&c, 1201.0..=1205.0));
    assert!(!dozing(&c, 1207.0..=1266.0));
}

#[test]
fn no_jolt_into_a_password_field() {
    // Review Focus 1: the eyes stay covered
    let c = cat_with(1200.0, &[0.0..=1230.0], 1210.0, |c| {
        c.send(SecureInputChanged { on: true }, 1206.0)
    });
    let window: Vec<_> = c
        .frames()
        .iter()
        .filter(|f| f.t >= 1206.0 && f.t <= 1209.0)
        .collect();
    assert!(window.iter().any(|f| f.output.mode == Mode::COVERING_EYES));
    assert!(
        !window
            .iter()
            .any(|f| f.output.gestures.contains(&Gesture::caught_napping()))
    );
}

#[test]
fn head_bobs_while_dozing() {
    let c = cat(&[0.0..=1215.0], 1215.0);
    let dy: Vec<f64> = c
        .frames()
        .iter()
        .filter(|f| f.t >= 1207.0 && f.t <= 1213.0 && f.output.mode == Mode::DOZING_AT_KEYS)
        .map(|f| f.pose.head_offset.dy)
        .collect();
    assert!(dy.len() > 20);
    let max = dy.iter().copied().reduce(catav_core::math::max);
    let min = dy.iter().copied().reduce(catav_core::math::min);
    assert!(max.unwrap_or(0.0) - min.unwrap_or(0.0) >= 1.5);
}

#[test]
fn switch_off_wakes_at_once() {
    let mut off = BrainConfig::new();
    off.modules.set(DozingModule::AFTER, 1200.0);
    off.set_break_reminder(None);
    off.modules.set_on(ModuleID::DOZING, false);
    let c = cat_with(1200.0, &[0.0..=1230.0], 1230.0, |c| c.set(off, 1210.0));
    assert!(dozing(&c, 1201.0..=1209.0));
    assert!(!dozing(&c, 1210.4..=1230.0));
}
