//! The polled senses (`MacShellTests/SenseLoopTests.swift`, all 5 tests, with their values): read
//! only while wanted, at once when they become wanted, changes only; and the battery's change
//! rule (`Catav/Input/BatterySensor.swift`) and the sense table.

use catav_core::behavior::module::BehaviorModule;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::senses::stimulus::Stimulus;
use catav_core::modules::battery::battery_fact::BatteryChanged;
use catav_core::modules::battery::battery_module::BatteryModule;
use catav_core::modules::keyboard_backlight::keyboard_backlight_changed::KeyboardBacklightChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::music::music_module::MusicModule;
use catav_core::modules::popcorn::video_playing_changed::VideoSense;
use catav_shell::senses::{
    BatteryReading, PolledSense, SenseLoop, Sensor, battery_changed, battery_sense, senses_wanted,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A sensor whose readings are scripted (the last one repeats), counting its reads.
struct Rig<R> {
    readings: Vec<R>,
    reads: Rc<Cell<usize>>,
}

impl<R: Clone> Rig<R> {
    fn new(readings: Vec<R>) -> (Rig<R>, Rc<Cell<usize>>) {
        let reads = Rc::new(Cell::new(0));
        (
            Rig {
                readings,
                reads: reads.clone(),
            },
            reads,
        )
    }
}

impl<R: Clone> Sensor for Rig<R> {
    type Reading = R;
    fn read(&mut self) -> R {
        self.reads.set(self.reads.get() + 1);
        if self.readings.len() > 1 {
            self.readings.remove(0)
        } else {
            self.readings[0].clone()
        }
    }
}

#[derive(Debug)]
struct Reading {
    value: i32,
}
impl Stimulus for Reading {}

#[derive(Debug)]
struct Playing {
    on: bool,
}
impl Stimulus for Playing {}

fn values(sent: &[Box<dyn Stimulus>]) -> Vec<i32> {
    sent.iter()
        .filter_map(|s| s.as_ref().get::<Reading>().map(|r| r.value))
        .collect()
}

fn playing(sent: &[Box<dyn Stimulus>]) -> Vec<bool> {
    sent.iter()
        .filter_map(|s| s.as_ref().get::<Playing>().map(|p| p.on))
        .collect()
}

fn reading(v: &i32) -> Box<dyn Stimulus> {
    Box::new(Reading { value: *v })
}

fn tick(l: &mut SenseLoop, on_screen: bool, sent: &mut Vec<Box<dyn Stimulus>>) {
    sent.extend(l.tick(&ModuleSettings::new(), on_screen));
}

#[test]
fn reads_only_while_wanted() {
    let (rig, reads) = Rig::new(vec![1]);
    let want = Rc::new(Cell::new(false));
    let w = want.clone();
    let mut l = SenseLoop::new();
    l.add(PolledSense::new(2, move |_, _| w.get(), reading), rig);
    let mut sent = vec![];
    for _ in 0..10 {
        tick(&mut l, true, &mut sent);
    }
    assert_eq!(reads.get(), 0);
    want.set(true);
    for _ in 0..6 {
        tick(&mut l, true, &mut sent);
    }
    assert_eq!(reads.get(), 3, "at once, then every 2 ticks");
}

#[test]
fn sends_only_changes() {
    let (rig, _) = Rig::new(vec![1, 1, 2]);
    let mut l = SenseLoop::new();
    l.add(PolledSense::new(1, |_, _| true, reading), rig);
    let mut sent = vec![];
    for _ in 0..3 {
        tick(&mut l, true, &mut sent);
    }
    assert_eq!(values(&sent), [1, 2]);
}

#[test]
fn becoming_wanted_reads_at_once() {
    let (rig, reads) = Rig::new(vec![1]);
    let ticks = Rc::new(Cell::new(0));
    let t = ticks.clone();
    let mut l = SenseLoop::new();
    l.add(PolledSense::new(4, move |_, _| t.get() >= 3, reading), rig);
    let mut sent = vec![];
    while ticks.get() < 3 {
        tick(&mut l, true, &mut sent);
        ticks.set(ticks.get() + 1);
    }
    assert_eq!(reads.get(), 0);
    tick(&mut l, true, &mut sent); // tick 3: wanted now
    assert_eq!(reads.get(), 1);
}

#[test]
fn hiding_the_cat_sends_the_off_reading_once() {
    let (rig, reads) = Rig::new(vec![true]);
    let mut l = SenseLoop::new();
    l.add(
        PolledSense::new(
            4,
            |_, on_screen| on_screen,
            |on: &bool| -> Box<dyn Stimulus> { Box::new(Playing { on: *on }) },
        )
        .with_off_reading(false),
        rig,
    );
    let mut sent = vec![];
    tick(&mut l, true, &mut sent);
    for _ in 0..5 {
        tick(&mut l, false, &mut sent);
    }
    assert_eq!(playing(&sent), [true, false]);
    let reads_before = reads.get();
    tick(&mut l, true, &mut sent); // shown again: read at once
    assert_eq!(reads.get(), reads_before + 1);
    assert_eq!(playing(&sent), [true, false, true]);
}

#[test]
fn coming_back_reports_the_first_reading_even_if_unchanged() {
    let (rig, _) = Rig::new(vec![Some(0.5)]);
    let want = Rc::new(Cell::new(true));
    let w = want.clone();
    let mut l = SenseLoop::new();
    l.add(
        PolledSense::new(
            2,
            move |_, _| w.get(),
            |level: &Option<f64>| -> Box<dyn Stimulus> {
                Box::new(KeyboardBacklightChanged { level: *level })
            },
        )
        .with_changed(|old, new| KeyboardBacklightModule::should_report(old.copied(), *new)),
        rig,
    );
    let mut sent = vec![];
    tick(&mut l, true, &mut sent);
    want.set(false);
    for _ in 0..3 {
        tick(&mut l, true, &mut sent);
    }
    assert_eq!(
        sent.len(),
        1,
        "nothing sent while unwanted (no off reading)"
    );
    want.set(true);
    tick(&mut l, true, &mut sent);
    let levels: Vec<Option<f64>> = sent
        .iter()
        .filter_map(|s| {
            s.as_ref()
                .get::<KeyboardBacklightChanged>()
                .map(|k| k.level)
        })
        .collect();
    assert_eq!(levels, [Some(0.5), Some(0.5)]);
}

/// A closure is a sensor too, and the loop keeps each sense's state apart.
#[test]
fn closures_are_sensors_and_senses_keep_apart() {
    let n = Rc::new(RefCell::new(0));
    let counter = n.clone();
    let mut l = SenseLoop::new();
    l.add(PolledSense::new(1, |_, _| true, reading), move || {
        *counter.borrow_mut() += 1;
        *counter.borrow()
    });
    l.add(PolledSense::new(1, |_, _| false, reading), || 99);
    let mut sent = vec![];
    for _ in 0..3 {
        tick(&mut l, true, &mut sent);
    }
    assert_eq!(values(&sent), [1, 2, 3]);
    assert_eq!(*n.borrow(), 3);
}

// MARK: - The battery

/// `BatteryReading.changed`: the first reading, a whole percent's change, the charger going in
/// or out, a level appearing or going.
#[test]
fn battery_changes_by_whole_percents_and_the_charger() {
    let at = |level: Option<f64>, charging: bool| BatteryReading { level, charging };
    let half = at(Some(0.5), false);
    assert!(battery_changed(None, &half), "the first reading");
    assert!(!battery_changed(Some(&half), &half));
    assert!(!battery_changed(Some(&half), &at(Some(0.505), false)));
    assert!(!battery_changed(Some(&half), &at(Some(0.4951), false)));
    assert!(battery_changed(Some(&half), &at(Some(0.51), false)));
    assert!(battery_changed(Some(&half), &at(Some(0.49), false)));
    assert!(
        battery_changed(Some(&half), &at(Some(0.5), true)),
        "plugged in"
    );
    assert!(
        battery_changed(Some(&half), &at(None, false)),
        "battery gone"
    );
    assert!(
        battery_changed(Some(&at(None, false)), &half),
        "battery back"
    );
    assert!(!battery_changed(Some(&at(None, false)), &at(None, false)));
}

/// The Mac's battery sense: every 60 ticks while the feature is on, its changes as
/// `BatteryChanged`, and "no battery" when the feature goes off (the next reading is a fresh
/// baseline).
#[test]
fn battery_sense_is_the_macs() {
    let sense = battery_sense();
    assert_eq!(sense.every, 60);
    let mut on = ModuleSettings::new();
    on.set_on(BatteryModule.id(), true);
    let mut off = ModuleSettings::new();
    off.set_on(BatteryModule.id(), false);
    let readings = vec![BatteryReading {
        level: Some(0.8),
        charging: true,
    }];
    let (rig, reads) = Rig::new(readings);
    let mut l = SenseLoop::new();
    l.add(sense, rig);
    let first = l.tick(&on, false);
    let sent: Vec<BatteryChanged> = first
        .iter()
        .filter_map(|s| s.as_ref().get::<BatteryChanged>().copied())
        .collect();
    assert_eq!(
        sent,
        [BatteryChanged {
            level: Some(0.8),
            charging: true
        }]
    );
    for _ in 0..59 {
        assert!(l.tick(&on, false).is_empty());
    }
    assert_eq!(reads.get(), 1);
    let _ = l.tick(&on, false);
    assert_eq!(reads.get(), 2, "every 60 ticks");
    let gone = l.tick(&off, false);
    let sent: Vec<BatteryChanged> = gone
        .iter()
        .filter_map(|s| s.as_ref().get::<BatteryChanged>().copied())
        .collect();
    assert_eq!(
        sent,
        [BatteryChanged {
            level: None,
            charging: false
        }]
    );
}

/// Which senses the settings want: the core's rules, as `catav_senses_wanted` answers.
#[test]
fn senses_wanted_follows_the_core() {
    let mut s = ModuleSettings::new();
    for on in [false, true] {
        s.set_on(BatteryModule.id(), on);
        s.set_on(MusicModule.id(), !on);
        let w = senses_wanted(&s);
        assert_eq!(w.backlight, KeyboardBacklightModule::wants_readings(&s));
        assert_eq!(w.video, VideoSense::wanted(&s));
        assert_eq!(w.battery, on);
        assert_eq!(w.music, !on);
    }
}
