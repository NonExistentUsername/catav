//! The module traces: each module's leaves, props, couplings and switches, tick by tick, in
//! `tests/fixtures/golden-modules`.
//!
//! Each line is the golden traces' line for the tick, recorded with decision tracing on, then
//! ` | props` and each prop the cat shows as ` <id>=<fill>/<variant>` (` -` when none), then
//! ` why <condition>` for each mode change and ` redirect <activity>` for each request that woke
//! the cat. They are byte-identical on macOS. Elsewhere a token differs only by less than 1e-9 when
//! it is a number on its own; a prop's token (`<id>=<fill>/<variant>`) is not one, so it is compared
//! exactly everywhere.
//!
//! Each scenario names what its trace must show and what it must not. Recording refuses a
//! scenario that misses one, or that doesn't trace the same three times in a row.
//!
//! Recording (only on a known-good baseline), run in `rust/`:
//! `CATAV_RECORD_MODULE_TRACES=1 cargo test -p catav-core --test golden_modules [filter]`.
//! `CATAV_MODULE_TRACES_OUT=<dir>` records somewhere else, so you can compare first.
//!
//! `scripts/baseline/replay-2.0.0.sh` runs this target, with these fixtures, against the released 2.0.0.

mod breaks;
mod couplings;
mod desktop;
mod leaves;
mod props;
mod scenario;
#[path = "../support/mod.rs"]
mod support;
mod toggles;

use scenario::ModuleScenario;
use std::path::{Path, PathBuf};
use support::golden_files::{assert_same_trace, deflate, inflate};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/golden-modules")
}

fn recording_dir() -> Option<PathBuf> {
    if std::env::var("CATAV_RECORD_MODULE_TRACES").as_deref() != Ok("1") {
        return None;
    }
    Some(
        std::env::var_os("CATAV_MODULE_TRACES_OUT")
            .map(Into::into)
            .unwrap_or_else(fixtures_dir),
    )
}

fn by_name(name: &str) -> ModuleScenario {
    TABLE
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, build)| build())
        .unwrap_or_else(|| panic!("no scenario {name}"))
}

fn assert_no_problems(name: &str, s: &ModuleScenario, now: &str) {
    let problems = s.problems(now);
    assert!(problems.is_empty(), "{name}: {}", problems.join("; "));
}

/// Writes `<name>.trace.zlib` into `dir`, after checking the scenario traces the same three
/// times and shows what it names.
fn record(name: &str, s: &ModuleScenario, now: &str, dir: &Path) {
    if s.trace() != now || s.trace() != now {
        panic!("{name}: not deterministic over 3 runs");
    }
    assert!(
        !(s.shows.is_empty() && s.lacks.is_empty()),
        "{name} names nothing it must show or lack"
    );
    assert_no_problems(name, s, now);
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join(format!("{name}.trace.zlib")), deflate(now)).unwrap();
}

fn check(name: &str) {
    let s = by_name(name);
    let now = s.trace();
    if let Some(dir) = recording_dir() {
        record(name, &s, &now, &dir);
        return;
    }
    let path = fixtures_dir().join(format!("{name}.trace.zlib"));
    let packed = std::fs::read(&path).unwrap_or_else(|e| {
        panic!("{name}: no fixture ({e}); record it with CATAV_RECORD_MODULE_TRACES=1")
    });
    assert_same_trace(name, &inflate(name, &packed), &now);
    assert_no_problems(name, &s, &now);
}

macro_rules! module_traces {
    ($($test:ident => $name:literal => $build:path),+ $(,)?) => {
        /// Every scenario: its fixture's name and its builder, in the families' order.
        const TABLE: &[(&str, fn() -> ModuleScenario)] = &[$(($name, $build)),+];
        $(#[test] fn $test() { check($name); })+
    };
}

module_traces! {
    leaf_battery_flat => "batteryFlat" => leaves::battery_flat,
    leaf_dozing_at_keys => "dozingAtKeys" => leaves::dozing_at_keys,
    leaf_watching_video => "watchingVideo" => leaves::watching_video,
    leaf_new_years_eve => "newYearsEve" => leaves::new_years_eve,
    leaf_routine => "routine" => leaves::routine,
    leaf_battery_low => "batteryLow" => leaves::battery_low,
    leaf_listening => "listening" => leaves::listening,
    leaf_listening_with_headphones => "listeningWithHeadphones" => leaves::listening_with_headphones,
    prop_tea => "tea" => props::tea,
    prop_popcorn_refill => "popcornRefill" => props::popcorn_refill,
    prop_santa_hat_and_snow => "santaHatAndSnow" => props::santa_hat_and_snow,
    prop_new_year_decorations => "newYearDecorations" => props::new_year_decorations,
    prop_keyboard_backlight => "keyboardBacklight" => props::keyboard_backlight,
    prop_charging_bolt => "chargingBolt" => props::charging_bolt,
    prop_night_light => "nightLight" => props::night_light,
    prop_headphones => "headphones" => props::headphones,
    prop_copy_chip => "copyChip" => props::copy_chip,
    prop_caps_lock_light => "capsLockLight" => props::caps_lock_light,
    prop_routine_props => "routineProps" => props::routine_props,
    coupling_video_with_music_not_popcorn => "videoWithMusicNotPopcorn" => couplings::video_with_music_not_popcorn,
    coupling_video_with_popcorn_not_music => "videoWithPopcornNotMusic" => couplings::video_with_popcorn_not_music,
    coupling_headphones_off_with_music => "headphonesOffWithMusic" => couplings::headphones_off_with_music,
    coupling_welcome_back_on => "welcomeBackOn" => couplings::welcome_back_on,
    coupling_welcome_back_off => "welcomeBackOff" => couplings::welcome_back_off,
    coupling_routine_while_asleep => "routineWhileAsleep" => couplings::routine_while_asleep,
    coupling_new_year_wake_call_off => "newYearWakeCallOff" => couplings::new_year_wake_call_off,
    nudge_gap => "breakGap" => breaks::break_gap,
    nudge_while_petted_45 => "breakWhilePetted45" => breaks::break_while_petted_45,
    nudge_while_petted_90 => "breakWhilePetted90" => breaks::break_while_petted_90,
    toggle_sleep_toggled => "sleepToggled" => toggles::sleep_toggled,
    toggle_routines_toggled => "routinesToggled" => toggles::routines_toggled,
    toggle_welcome_back_toggled => "welcomeBackToggled" => toggles::welcome_back_toggled,
    toggle_idle_life_toggled => "idleLifeToggled" => toggles::idle_life_toggled,
    toggle_petting_toggled => "pettingToggled" => toggles::petting_toggled,
    toggle_reactions_toggled => "reactionsToggled" => toggles::reactions_toggled,
    toggle_dozing_toggled => "dozingToggled" => toggles::dozing_toggled,
    toggle_break_reminders_toggled => "breakRemindersToggled" => toggles::break_reminders_toggled,
    toggle_popcorn_toggled => "popcornToggled" => toggles::popcorn_toggled,
    toggle_headphones_toggled => "headphonesToggled" => toggles::headphones_toggled,
    toggle_music_toggled => "musicToggled" => toggles::music_toggled,
    toggle_battery_toggled => "batteryToggled" => toggles::battery_toggled,
    toggle_keyboard_backlight_toggled => "keyboardBacklightToggled" => toggles::keyboard_backlight_toggled,
    toggle_night_eyes_toggled => "nightEyesToggled" => toggles::night_eyes_toggled,
    toggle_christmas_toggled => "christmasToggled" => toggles::christmas_toggled,
    toggle_new_year_toggled => "newYearToggled" => toggles::new_year_toggled,
    desktop_linux => "desktopLinux" => desktop::desktop_linux,
}

#[cfg(test)]
mod format {
    use super::scenario::{ModuleScenario, Subject};
    use super::support::trace::{line, module_line};
    use catav_core::animation::pose::Pose;
    use catav_core::behavior::activity::Activity;
    use catav_core::behavior::cat_brain::{BrainOutput, Gaze};
    use catav_core::behavior::decision::Decision;
    use catav_core::behavior::gesture::Gesture;
    use catav_core::behavior::modes::mode::Mode;
    use catav_core::behavior::modes::priority::Priority;
    use catav_core::behavior::props::{PropID, PropState};
    use catav_core::cat::CatFrame;

    fn frame(props: Vec<PropState>, decisions: Vec<Decision>) -> CatFrame {
        CatFrame {
            output: BrainOutput {
                mode: Mode::IDLE,
                started_activity: None,
                gestures: vec![],
                paw_commands: vec![],
                gaze: Gaze::None,
                in_zone: false,
                purring: false,
                decisions,
                props,
            },
            pose: Pose::sitting(),
            pressed_keys: vec![],
            landed_keys: vec![],
        }
    }

    #[test]
    fn a_module_line_adds_props_why_and_redirect() {
        let f = frame(
            vec![
                PropState::new(PropID::TEA_MUG, 0.5),
                PropState {
                    id: PropID::GARLAND,
                    fill: 1.0,
                    variant: 35,
                },
            ],
            vec![
                Decision::Redirected {
                    to: Mode::IDLE,
                    by: Activity::wave(),
                },
                Decision::ModeChanged {
                    from: Mode::TYPING,
                    to: Mode::IDLE,
                    priority: Priority::FALLBACK,
                    condition: "Always",
                },
            ],
        );
        assert_eq!(
            module_line(1.5, &f),
            format!(
                "{} | props teaMug=0.5/0 garland=1/35 why Always redirect wave",
                line(1.5, &f)
            )
        );
    }

    #[test]
    fn a_module_line_without_props_or_mode_decisions_ends_in_a_dash() {
        let f = frame(
            vec![],
            vec![Decision::ActivityStarted {
                activity: Activity::wave(),
                requested: true,
            }],
        );
        assert_eq!(module_line(0.0, &f), format!("{} | props -", line(0.0, &f)));
    }

    #[test]
    fn a_subject_is_found_only_in_its_place() {
        let l = "1.5 watchingVideo eatPopcorn perkUp,startle - | props teaMug=1/0 why WatchingVideo redirect wave";
        for s in [
            Subject::Mode(Mode::WATCHING_VIDEO),
            Subject::Activity(Activity::eat_popcorn()),
            Subject::Gesture(Gesture::startle()),
            Subject::Prop(PropID::TEA_MUG),
            Subject::Why("WatchingVideo"),
            Subject::Redirect(Activity::wave()),
        ] {
            assert!(s.found_in(l), "{s}");
        }
        for s in [
            Subject::Mode(Mode::IDLE),
            Subject::Activity(Activity::wave()),
            Subject::Gesture(Gesture::welcome_back()),
            Subject::Prop(PropID::POPCORN_BUCKET),
            Subject::Why("Always"),
            Subject::Redirect(Activity::eat_popcorn()),
        ] {
            assert!(!s.found_in(l), "{s}");
        }
    }

    #[test]
    fn a_time_bounded_subject_is_found_only_between_its_times() {
        let l = "45 watchingVideo - - | props -";
        let mode = || Box::new(Subject::Mode(Mode::WATCHING_VIDEO));
        assert!(Subject::Between(30.0, 60.0, mode()).found_in(l));
        assert!(!Subject::Between(45.0, 60.0, mode()).found_in(l));
        assert!(!Subject::Between(30.0, 45.0, mode()).found_in(l));
        assert!(!Subject::Between(60.0, f64::INFINITY, mode()).found_in(l));
        let other = Box::new(Subject::Mode(Mode::IDLE));
        assert!(!Subject::Between(30.0, 60.0, other).found_in(l));
        let any = Subject::Any(vec![
            Subject::Mode(Mode::IDLE),
            Subject::Mode(Mode::WATCHING_VIDEO),
        ]);
        assert!(any.found_in(l));
        assert!(!Subject::Any(vec![Subject::Mode(Mode::IDLE)]).found_in(l));
    }

    #[test]
    fn problems_name_a_missing_subject_and_an_unwanted_one() {
        let s = ModuleScenario::new(1.0, 10.0)
            .showing(vec![Subject::Mode(Mode::ASLEEP)])
            .lacking(vec![Subject::Mode(Mode::IDLE)]);
        assert_eq!(
            s.problems(&s.trace()),
            vec![
                "never shows mode asleep".to_string(),
                "shows mode idle at 0".to_string()
            ]
        );
    }
}

#[test]
fn switched_keeps_every_other_setting() {
    use catav_core::behavior::cat_brain::BrainConfig;
    use catav_core::behavior::module::ModuleID;
    use catav_core::input::key_event::ModifierSet;
    use catav_core::modules::routines::routines_module::RoutinesModule;
    use scenario::switched;
    // Every field of the config holds a non-default value.
    let mut base = BrainConfig::new();
    base.set_sleep_delay(30.0);
    base.modules.set(RoutinesModule::OFTEN, 2.0);
    base.modules.set_on(ModuleID::POPCORN, false);
    base.mirroring_paused = true;
    base.shortcut_modifier = ModifierSet::CONTROL;

    let off = switched(&base, ModuleID::NEW_YEAR, false);
    assert_eq!(off.sleep_delay(), 30.0);
    assert_eq!(off.modules.get(RoutinesModule::OFTEN), 2.0);
    assert!(!off.modules.is_on_id(ModuleID::POPCORN, true));
    assert!(off.mirroring_paused);
    assert_eq!(off.shortcut_modifier, ModifierSet::CONTROL);
    assert!(!off.modules.is_on_id(ModuleID::NEW_YEAR, true));
    // Only that switch changed: undoing it gives back the base.
    let mut expected = base.clone();
    expected.modules.set_on(ModuleID::NEW_YEAR, false);
    assert_eq!(off, expected);
    assert_ne!(off, base);

    let on = switched(&off, ModuleID::NEW_YEAR, true);
    assert!(on.modules.is_on_id(ModuleID::NEW_YEAR, true));
    assert!(!on.modules.is_on_id(ModuleID::POPCORN, true));
    assert!(on.mirroring_paused);
    assert_eq!(on.shortcut_modifier, ModifierSet::CONTROL);
    assert_eq!(on.sleep_delay(), 30.0);
    assert_eq!(on.modules.get(RoutinesModule::OFTEN), 2.0);
}

#[test]
fn every_fixture_has_a_scenario() {
    use std::collections::BTreeSet;
    let stems: BTreeSet<String> = std::fs::read_dir(fixtures_dir())
        .expect("fixtures directory")
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter_map(|n| n.strip_suffix(".trace.zlib").map(str::to_string))
        .collect();
    let names: BTreeSet<String> = TABLE.iter().map(|(n, _)| n.to_string()).collect();
    assert_eq!(names.len(), TABLE.len(), "a scenario name is used twice");
    assert_eq!(stems, names);
}

#[test]
fn the_recorder_writes_what_check_reads() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("module-traces-recorded");
    let _ = std::fs::remove_dir_all(&dir);
    let s = by_name("batteryFlat");
    let now = s.trace();
    record("batteryFlat", &s, &now, &dir);
    let packed = std::fs::read(dir.join("batteryFlat.trace.zlib")).unwrap();
    assert_eq!(inflate("batteryFlat", &packed), now);
}

#[test]
fn every_scenario_names_a_subject() {
    for (name, build) in TABLE {
        let s = build();
        assert!(
            !(s.shows.is_empty() && s.lacks.is_empty()),
            "{name} names nothing it must show or lack"
        );
    }
}

#[test]
fn every_toggle_scene_proves_its_switch_or_declares_why_not() {
    use scenario::Subject;
    let timed = |list: &[Subject]| list.iter().any(|s| matches!(s, Subject::Between(..)));
    let mut declared = vec![];
    for (name, build) in TABLE {
        let s = build();
        if !s.exceptions.is_empty() {
            assert!(s.exceptions.iter().all(|r| !r.is_empty()), "{name}");
            declared.push(*name);
        }
        if name.ends_with("Toggled") {
            assert!(
                timed(&s.lacks),
                "{name} does not say what is gone while it is off"
            );
            assert!(
                timed(&s.shows) || !s.exceptions.is_empty(),
                "{name} does not say what comes back, or why nothing does"
            );
        }
    }
    assert_eq!(declared, ["breakRemindersToggled"]);
}

#[test]
fn the_recorder_refuses_a_scenario_that_misses_its_subject() {
    use scenario::Subject;
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("module-traces-refused");
    let _ = std::fs::remove_dir_all(&dir);
    let s = ModuleScenario::new(1.0, 10.0).showing(vec![Subject::Mode(
        catav_core::behavior::modes::mode::Mode::ASLEEP,
    )]);
    let now = s.trace();
    let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        record("misses", &s, &now, &dir)
    }));
    let message = refused.expect_err("the recorder wrote a scenario that misses its subject");
    let message = message
        .downcast_ref::<String>()
        .cloned()
        .unwrap_or_default();
    assert!(
        message.contains("misses: never shows mode asleep"),
        "{message}"
    );
    assert!(!dir.exists(), "a refused scenario left a file behind");
}
