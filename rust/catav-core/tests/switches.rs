//! `CatKitTests/SwitchesTests.swift`: `SwitchesTests` and `FrictionTests`.
//!
//! Module switches and options, enforced by the system: an off module's moods don't start (a cat
//! in one leaves), its activities aren't picked, its rules are silent and its props slide away;
//! what's already in progress finishes. Options are typed reads with defaults; the old config
//! fields map onto them.

mod support;

use catav_core::animation::pose::Pose;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, Gaze};
use catav_core::behavior::catalog_builder::CatalogBuilder;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::{BehaviorModule, ModuleID};
use catav_core::behavior::module_settings::{
    ModuleSettings, SettingKey, SettingKind, SettingSpec, SettingValue,
};
use catav_core::behavior::props::{PropID, PropState};
use catav_core::geom::Point;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::modules::break_reminders::break_reminders_module::BreakRemindersModule;
use catav_core::modules::petting::petting_module::PettingModule;
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use catav_core::modules::sleep::sleep_module::SleepModule;
use std::collections::BTreeSet;
use std::sync::Arc;
use support::events::GoldenScenarios;
use support::frame_at;
use support::test_cat::{Frame, TestCat};
use support::trace;

// MARK: - SwitchesTests

fn bucket(f: &Frame) -> Option<PropState> {
    f.output
        .props
        .iter()
        .find(|p| p.id == PropID::POPCORN_BUCKET)
        .copied()
}

fn modes_of(cat: &TestCat) -> BTreeSet<Mode> {
    cat.frames().iter().map(|f| f.output.mode).collect()
}

/// `config` with the module switched off.
fn off(id: ModuleID, config: BrainConfig) -> BrainConfig {
    let mut c = config;
    c.modules.set_on(id, false);
    c
}

fn cat_with(config: BrainConfig, fps: f64) -> TestCat {
    TestCat::with(BehaviorCatalog::standard(), config, fps, false)
}

/// The modes a cat with `config` goes through until `end`, given what happens.
fn modes(config: BrainConfig, end: f64, script: impl FnOnce(&mut TestCat)) -> BTreeSet<Mode> {
    let mut cat = cat_with(config, 10.0);
    script(&mut cat);
    cat.run(end);
    modes_of(&cat)
}

fn sleepy() -> BrainConfig {
    GoldenScenarios::config(|c| c.set_sleep_delay(6.0))
}

#[test]
fn each_module_off_stops_its_moods() {
    assert!(modes(sleepy(), 20.0, |_| {}).contains(&Mode::ASLEEP));
    assert!(!modes(off(ModuleID::SLEEP, sleepy()), 20.0, |_| {}).contains(&Mode::ASLEEP));
    assert!(!modes(off(ModuleID::SLEEP, sleepy()), 20.0, |_| {}).contains(&Mode::DROWSY));

    let video = |c: &mut TestCat| c.send(VideoPlayingChanged { on: true }, 0.0);
    assert!(modes(BrainConfig::new(), 10.0, video).contains(&Mode::WATCHING_VIDEO));
    let mut no_popcorn = cat_with(off(ModuleID::POPCORN, BrainConfig::new()), 10.0);
    video(&mut no_popcorn);
    no_popcorn.run(40.0);
    assert!(!modes_of(&no_popcorn).contains(&Mode::WATCHING_VIDEO));
    assert!(
        no_popcorn
            .frames()
            .iter()
            .all(|f| f.output.props.is_empty())
    );

    let strokes = |c: &mut TestCat| c.stroke(1.0, 5.0);
    assert!(modes(BrainConfig::new(), 8.0, strokes).contains(&Mode::PETTING));
    assert!(
        !modes(off(ModuleID::PETTING, BrainConfig::new()), 8.0, strokes).contains(&Mode::PETTING)
    );

    // Ruling R3: break reminders configured on (every 3 s), then switched off before typing starts.
    let breaks = GoldenScenarios::config(|c| c.set_break_reminder(Some(3.0)));
    let typing = |c: &mut TestCat| c.r#type(&"a".repeat(12), 0.5, 0.5);
    assert!(modes(breaks.clone(), 40.0, typing).contains(&Mode::BREAK_NUDGE));
    assert!(
        !modes(off(ModuleID::BREAK_REMINDERS, breaks), 40.0, typing).contains(&Mode::BREAK_NUDGE)
    );
}

#[test]
fn sleep_off_while_asleep_wakes_cleanly() {
    // Review Focus 1
    let mut cat = cat_with(sleepy(), 30.0);
    cat.set(off(ModuleID::SLEEP, sleepy()), 8.0);
    cat.run(9.0);
    assert_eq!(frame_at(&cat, 7.0).output.mode, Mode::ASLEEP);
    assert!(frame_at(&cat, 7.9).pose.zzz);
    assert_ne!(frame_at(&cat, 8.1).output.mode, Mode::ASLEEP);
    assert!(!frame_at(&cat, 9.0).pose.zzz);
}

#[test]
fn idle_life_off_never_picks_anything() {
    // Review Focus 2
    let mut cat = cat_with(
        off(
            ModuleID::IDLE_LIFE,
            GoldenScenarios::config(|c| c.set_sleep_delay(900.0)),
        ),
        5.0,
    );
    cat.pointer(Point::new(40.0, 150.0), 1.0);
    cat.run(400.0);
    assert!(modes_of(&cat).contains(&Mode::DROWSY));
    // None of Idle life's own (a routine, from its own module, may still come after 90 s away).
    let catalog = BehaviorCatalog::standard();
    assert!(
        cat.started_activities()
            .iter()
            .all(|a| catalog.owner_of_activity(a) != ModuleID::IDLE_LIFE)
    );
    // A resting cat sits still: eyes ahead rather than on the pointer.
    assert!(cat.frames().iter().all(|f| f.output.gaze == Gaze::None));
}

#[test]
fn off_rules_are_silent() {
    fn gestures(config: BrainConfig) -> Vec<Gesture> {
        let mut cat = cat_with(config, 30.0);
        for i in 0..6 {
            cat.press(KeyCode::DELETE, 0.5 + (i as f64) * 0.2);
        }
        cat.press(KeyCode::RETURN, 2.0);
        cat.run(4.0);
        cat.gestures()
    }
    let on = gestures(BrainConfig::new());
    let silent = gestures(off(ModuleID::REACTIONS, BrainConfig::new()));
    assert!(on.contains(&Gesture::enter_tap()) && on.contains(&Gesture::ears_flat()));
    assert!(!silent.contains(&Gesture::enter_tap()));
    assert!(!silent.contains(&Gesture::ears_flat()));
}

#[test]
fn off_props_slide_away_and_resume() {
    let mut cat = cat_with(BrainConfig::new(), 10.0);
    cat.send(VideoPlayingChanged { on: true }, 0.0);
    cat.set(off(ModuleID::POPCORN, BrainConfig::new()), 10.0);
    cat.set(BrainConfig::new(), 15.0);
    cat.run(16.0);
    let before = bucket(frame_at(&cat, 9.9));
    assert!(before.is_some());
    assert!(
        cat.frames()
            .iter()
            .filter(|f| f.t >= 10.1 && f.t < 15.0)
            .all(|f| f.output.props.is_empty())
    );
    assert_ne!(frame_at(&cat, 12.0).output.mode, Mode::WATCHING_VIDEO);
    assert_eq!(bucket(frame_at(&cat, 15.1)), before);
    assert_eq!(frame_at(&cat, 15.1).output.mode, Mode::WATCHING_VIDEO);
}

#[test]
fn in_progress_things_finish() {
    fn pose(groom: bool) -> Pose {
        let mut cat = TestCat::new();
        if groom {
            cat.play(&Activity::groom(), 1.0);
        }
        cat.set(off(ModuleID::IDLE_LIFE, BrainConfig::new()), 1.5);
        cat.run(3.0);
        cat.pose().clone()
    }
    assert_ne!(pose(true), pose(false));
}

#[test]
fn options_accept_values_outside_their_choices() {
    // Review Focus 5
    let mut config = BrainConfig::new();
    config.set_sleep_delay(12.0);
    assert_eq!(config.modules.get(SleepModule::FALL_ASLEEP_AFTER), 12.0);
    assert_eq!(config.sleep_delay(), 12.0);
    let spec = SleepModule
        .settings()
        .into_iter()
        .find(|s| s.name == SleepModule::FALL_ASLEEP_AFTER.name);
    let Some(SettingKind::Choice(choices)) = spec.map(|s| s.kind) else {
        panic!("Fall asleep after is a choice");
    };
    assert!(!choices.iter().any(|c| c.1 == 12.0));
}

#[test]
fn old_config_fields_map_onto_options() {
    let mut config = BrainConfig::new();
    config.set_break_reminder(Some(3.0));
    assert!(config.modules.is_on_id(ModuleID::BREAK_REMINDERS, false));
    assert_eq!(config.modules.get(BreakRemindersModule::EVERY), 3.0);
    config.set_break_reminder(None);
    assert!(!config.modules.is_on_id(ModuleID::BREAK_REMINDERS, false));
    assert_eq!(config.break_reminder(), None);
    config.set_reactions_enabled(false);
    assert!(!config.modules.is_on_id(ModuleID::REACTIONS, true));

    let defaults = BrainConfig::new();
    assert_eq!(defaults.sleep_delay(), 120.0);
    assert!(defaults.reactions_enabled());
    assert_eq!(defaults.break_reminder(), None);
    assert!(!defaults.mirroring_paused);
    assert_eq!(defaults.modules.get(SleepModule::FALL_ASLEEP_AFTER), 120.0);
    assert!(defaults.modules.get(SleepModule::BEDTIME));
    assert_eq!(defaults.modules.get(SleepModule::BEDTIME_START), 1380.0);
    assert_eq!(defaults.modules.get(SleepModule::BEDTIME_END), 360.0);
    assert!(!defaults.modules.get(PettingModule::PURR));
    assert_eq!(defaults.modules.get(PettingModule::PURR_VOLUME), 0.5);
    assert_eq!(defaults.modules.get(BreakRemindersModule::EVERY), 3000.0);
}

#[test]
fn switches_at_their_defaults_change_nothing() {
    let modules = BrainConfig::new().modules;
    assert_eq!(modules, ModuleSettings::new());
    for m in BehaviorCatalog::standard_modules() {
        assert_eq!(
            modules.is_on_id(m.id(), m.enabled_by_default()),
            m.enabled_by_default(),
            "{}",
            m.id()
        );
    }
}

#[test]
fn modules_declare_their_options() {
    fn names(m: &dyn BehaviorModule) -> Vec<&'static str> {
        m.settings().iter().map(|s| s.name).collect()
    }
    assert_eq!(
        names(&SleepModule),
        ["fallAsleepAfter", "bedtime", "bedtimeStart", "bedtimeEnd"]
    );
    assert_eq!(names(&PettingModule), ["purr", "purrVolume"]);
    assert_eq!(names(&BreakRemindersModule), ["every"]);
    assert_eq!(
        SleepModule
            .settings()
            .iter()
            .map(|s| s.shown_when)
            .collect::<Vec<_>>(),
        [None, None, Some("bedtime"), Some("bedtime")]
    );
    assert_eq!(
        PettingModule
            .settings()
            .iter()
            .map(|s| s.default_value)
            .collect::<Vec<_>>(),
        [SettingValue::Bool(false), SettingValue::Number(0.5)]
    );
    assert_eq!(
        SleepModule
            .settings()
            .iter()
            .map(|s| s.default_value)
            .collect::<Vec<_>>(),
        [
            SettingValue::Number(120.0),
            SettingValue::Bool(true),
            SettingValue::Number(1380.0),
            SettingValue::Number(360.0)
        ]
    );
    assert_eq!(
        BreakRemindersModule
            .settings()
            .iter()
            .map(|s| s.default_value)
            .collect::<Vec<_>>(),
        [SettingValue::Number(3000.0)]
    );
}

#[test]
fn settings_list_every_feature_once_in_a_readable_order() {
    let catalog = BehaviorCatalog::standard();
    let switchable: Vec<ModuleID> = catalog
        .modules()
        .iter()
        .filter(|m| m.switchable())
        .map(|m| m.id())
        .collect();
    let shown: Vec<ModuleID> = catalog.settings_order().iter().map(|m| m.id()).collect();
    assert_eq!(
        shown.iter().copied().collect::<BTreeSet<_>>(),
        switchable.iter().copied().collect::<BTreeSet<_>>()
    );
    assert_eq!(shown.len(), switchable.len());
    // Sleep and the routines of an absent cat first, the seasons last.
    assert_eq!(shown[..2], [ModuleID::SLEEP, ModuleID::ROUTINES]);
    assert_eq!(
        shown[shown.len() - 2..],
        [ModuleID::CHRISTMAS, ModuleID::NEW_YEAR]
    );
    assert!(SleepModule.summary().starts_with("Naps"));
}

#[test]
fn setting_shown_for_one_choice() {
    let mode = SettingKey::new(ModuleID::new("probe"), "mode", 0.0);
    let level = SettingKey::new(ModuleID::new("probe"), "level", 0.5);
    let extra = SettingKey::new(ModuleID::new("probe"), "extra", false);
    let note = SettingKey::new(ModuleID::new("probe"), "note", 1.0);
    let specs = [
        SettingSpec::number(
            mode,
            "Mode",
            SettingKind::Choice(vec![("A", 0.0), ("B", 1.0), ("Custom", 2.0)]),
        ),
        SettingSpec::number(level, "Level", SettingKind::Slider(0.0..=1.0))
            .with_shown_when_equals(mode, 2.0),
        SettingSpec::toggle(extra, "Extra"),
        SettingSpec::number(note, "Note", SettingKind::Slider(0.0..=1.0)).with_shown_when(extra),
    ];
    let mut s = ModuleSettings::new();
    assert!(!s.shows(&specs[1], &specs));
    assert!(!s.shows(&specs[3], &specs));
    assert!(s.shows(&specs[0], &specs));
    s.set(mode, 2.0);
    s.set(extra, true);
    assert!(s.shows(&specs[1], &specs));
    assert!(s.shows(&specs[3], &specs));
    s.set(mode, 1.0);
    assert!(!s.shows(&specs[1], &specs));
}

// MARK: - FrictionTests

/// A feature can't quietly fall to the bottom of Settings › Behavior, and the trace format names
/// every pose channel.
struct Extra;

impl BehaviorModule for Extra {
    fn id(&self) -> ModuleID {
        ModuleID::new("extra")
    }

    fn title(&self) -> &'static str {
        "Extra"
    }

    fn summary(&self) -> &'static str {
        "Test-only."
    }

    fn register(&self, _catalog: &mut CatalogBuilder) {}
}

#[test]
fn a_feature_without_a_settings_place_is_reported() {
    let mut modules = BehaviorCatalog::standard_modules();
    modules.push(Arc::new(Extra));
    assert_eq!(
        BehaviorCatalog::settings_order_problems(&modules),
        ["extra has no place in Settings › Behavior (BehaviorCatalog.settingsRanking)"]
    );
    assert!(
        BehaviorCatalog::settings_order_problems(&BehaviorCatalog::standard_modules()).is_empty()
    );
}

/// Swift compares key paths; here each channel is marked with a value of its own and found in the
/// trace's columns (`support::trace::columns` and `added`, Swift's `GoldenFormat`).
#[test]
fn every_pose_channel_is_in_the_trace_format() {
    let base = Pose::sitting();
    let listed = trace::columns(&base).len() + trace::added(&base).len();
    for (i, k) in Pose::SCALAR_CHANNELS.iter().enumerate() {
        let mark = 1000.5 + i as f64;
        let mut p = base.clone();
        (k.set)(&mut p, mark);
        let in_columns = trace::columns(&p).iter().filter(|v| **v == mark).count();
        let in_added = trace::added(&p).iter().filter(|(_, v)| *v == mark).count();
        assert_eq!(
            in_columns + in_added,
            1,
            "channel {i} must be in GoldenFormat.columns or .added, once"
        );
    }
    assert_eq!(listed, Pose::SCALAR_CHANNELS.len());
}
