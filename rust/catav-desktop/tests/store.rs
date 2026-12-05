//! What the app keeps between runs, in its config folder (`%APPDATA%\Catav`,
//! `$XDG_CONFIG_HOME/catav` or `~/.config/catav`): the module settings (`settings.json`,
//! `FileStorage`), its own preferences (`prefs.json`, `AppPrefs`) and the typing statistics
//! (`stats.json`, `StatsTracker`), each replaced whole when saved. The statistics are the
//! running app's: a lock says so, and a second process can't overwrite them. A file that can't
//! be read is set aside as `<name>.bad`, and the app starts fresh.

use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings_store::ModuleSettingsStore;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::stats::LocalDay;
use catav_desktop::store::{Store, config_dir_from};
use catav_shell::app::Desktop;
use catav_shell::prefs::{AppPrefs, CatSize};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const DAY: LocalDay = LocalDay {
    year: 2026,
    month: 12,
    day: 4,
};

/// A fresh folder of this test's own under the temp folder.
fn scratch(test: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir =
        std::env::temp_dir().join(format!("catav-store-{test}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn press(code: KeyCode, chars: &str, t: f64) -> KeyEvent {
    KeyEvent {
        kind: KeyEventKind::Down,
        code,
        is_repeat: false,
        characters: chars.to_string(),
        modifiers: ModifierSet::EMPTY,
        time: t,
    }
}

/// The statistics are loaded at start and saved whole: a later run sees the same days. A file
/// that isn't a stats file is set aside as `stats.json.bad`, and the app starts with an empty
/// book. While one store holds the statistics another can read them but not save over them.
#[test]
fn stats_are_kept_and_a_bad_file_set_aside() {
    let dir = scratch("stats");
    let desktop = Desktop::new();
    {
        let mut store = Store::open(&dir).unwrap();
        let mut stats = store.load_stats(&desktop);
        assert!(stats.report(DAY).unwrap().today.keys == 0);
        for (i, (code, c)) in [(KeyCode::C, "c"), (KeyCode::A, "a"), (KeyCode::T, "t")]
            .into_iter()
            .enumerate()
        {
            stats.record_key(&press(code, c, i as f64 * 0.2), DAY, i as f64 * 0.2);
        }
        store.save_stats(&stats).unwrap();
        assert!(dir.join("stats.json").is_file());

        // A second store meanwhile (another process would be one): it reads, it can't save.
        let mut other = Store::open(&dir).unwrap();
        let seen = other.load_stats(&desktop);
        assert_eq!(seen.report(DAY).unwrap().today.keys, 3);
        assert!(
            other.save_stats(&seen).is_err(),
            "the statistics are the first's"
        );
    }
    // The next run.
    let mut store = Store::open(&dir).unwrap();
    let stats = store.load_stats(&desktop);
    assert_eq!(stats.report(DAY).unwrap().today.keys, 3);
    assert_eq!(
        fs::read_dir(&dir).unwrap().count(),
        2,
        "stats.json and its lock, no temp file"
    );
    drop(store);

    // A file broken by hand (or a crash elsewhere): set aside, and a fresh book.
    fs::write(dir.join("stats.json"), "{\"days\": [oops").unwrap();
    let mut store = Store::open(&dir).unwrap();
    let stats = store.load_stats(&desktop);
    assert_eq!(stats.report(DAY).unwrap().today.keys, 0);
    assert_eq!(
        fs::read_to_string(dir.join("stats.json.bad")).unwrap(),
        "{\"days\": [oops"
    );
    assert!(!dir.join("stats.json").exists());
    store.save_stats(&stats).unwrap();
    assert!(dir.join("stats.json").is_file());
    drop(store);
    fs::remove_dir_all(&dir).unwrap();
}

/// The preferences (the anchor, the visibility, the mirroring pause) round-trip through
/// `prefs.json`; a file that isn't a JSON object is set aside and the desktop's defaults
/// stand. The module settings come from `settings.json` with the desktop's availability.
#[test]
fn prefs_and_settings_round_trip() {
    let dir = scratch("prefs");
    let desktop = Desktop::new();
    let store = Store::open(&dir).unwrap();
    assert_eq!(
        store.load_prefs(),
        AppPrefs::desktop(),
        "no file: the defaults"
    );
    let prefs = AppPrefs {
        cat_visible: false,
        mirroring_paused: true,
        display_id: Some(7),
        size: CatSize::Medium,
        ..AppPrefs::desktop()
    };
    store.save_prefs(&prefs).unwrap();
    assert_eq!(Store::open(&dir).unwrap().load_prefs(), prefs);

    fs::write(dir.join("prefs.json"), "[1, 2").unwrap();
    assert_eq!(store.load_prefs(), AppPrefs::desktop());
    assert_eq!(
        fs::read_to_string(dir.join("prefs.json.bad")).unwrap(),
        "[1, 2"
    );

    // Settings: what the file says, else the defaults; a bad file set aside.
    let christmas = ModuleSettingsStore::switch_key(ModuleID::CHRISTMAS);
    assert!(
        store
            .load_settings(&desktop)
            .is_on_id(ModuleID::CHRISTMAS, true)
    );
    fs::write(
        dir.join("settings.json"),
        format!("{{\"{christmas}\": false}}"),
    )
    .unwrap();
    assert!(
        !store
            .load_settings(&desktop)
            .is_on_id(ModuleID::CHRISTMAS, true)
    );
    // The desktop can't serve music: off whatever the file says.
    let music = ModuleSettingsStore::switch_key(ModuleID::MUSIC);
    fs::write(dir.join("settings.json"), format!("{{\"{music}\": true}}")).unwrap();
    assert!(
        !store
            .load_settings(&desktop)
            .is_on_id(ModuleID::MUSIC, true)
    );
    fs::write(dir.join("settings.json"), "nope").unwrap();
    assert!(
        store
            .load_settings(&desktop)
            .is_on_id(ModuleID::CHRISTMAS, true)
    );
    assert_eq!(
        fs::read_to_string(dir.join("settings.json.bad")).unwrap(),
        "nope"
    );
    drop(store);
    fs::remove_dir_all(&dir).unwrap();
}

/// The config folder: `%APPDATA%\Catav` on Windows; `$XDG_CONFIG_HOME/catav` on Linux when it
/// is an absolute path (the XDG rule), else `~/.config/catav`; none without either.
#[test]
fn the_config_folder_follows_the_platform() {
    let env = |pairs: &'static [(&'static str, &'static str)]| {
        move |key: &str| {
            pairs
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, v)| OsString::from(v))
        }
    };
    let linux = |pairs| config_dir_from(false, env(pairs));
    assert_eq!(
        linux(&[("XDG_CONFIG_HOME", "/x/cfg"), ("HOME", "/home/me")]),
        Some(Path::new("/x/cfg/catav").to_path_buf())
    );
    assert_eq!(
        linux(&[("XDG_CONFIG_HOME", "cfg"), ("HOME", "/home/me")]),
        Some(Path::new("/home/me/.config/catav").to_path_buf())
    );
    assert_eq!(
        linux(&[("XDG_CONFIG_HOME", ""), ("HOME", "/home/me")]),
        Some(Path::new("/home/me/.config/catav").to_path_buf())
    );
    assert_eq!(linux(&[("HOME", "")]), None);
    assert_eq!(linux(&[]), None);

    let windows = |pairs| config_dir_from(true, env(pairs));
    let appdata = windows(&[("APPDATA", "/Users/me/AppData/Roaming"), ("HOME", "/h")]).unwrap();
    assert_eq!(
        appdata,
        Path::new("/Users/me/AppData/Roaming").join("Catav")
    );
    assert_eq!(windows(&[("HOME", "/h")]), None);
}

/// What the Settings window changes reaches `settings.json` and comes back as the same
/// `ModuleSettings` (a switch, a toggle, a choice, a time of day, a place), and a save over a file
/// of another computer keeps its switch for a feature this one can't serve.
#[test]
fn settings_round_trip_through_the_file() {
    use catav_core::behavior::module_settings::SettingValue::{Bool, Number};
    use catav_core::modules::night_eyes::night_eyes_module::NightEyesModule;
    use catav_core::modules::sleep::sleep_module::SleepModule;
    let dir = scratch("settings-save");
    let desktop = Desktop::new();
    let store = Store::open(&dir).unwrap();
    let music = ModuleSettingsStore::switch_key(ModuleID::MUSIC);
    fs::write(dir.join("settings.json"), format!("{{\"{music}\": true}}")).unwrap();

    let mut settings = store.load_settings(&desktop);
    settings.set_on(ModuleID::CHRISTMAS, false);
    settings.set(SleepModule::BEDTIME, false);
    settings.set(SleepModule::FALL_ASLEEP_AFTER, 600.0);
    settings.set(SleepModule::BEDTIME_START, 1200.0);
    settings.set(NightEyesModule::LATITUDE, 48.9);
    settings.set(NightEyesModule::LONGITUDE, 2.3);
    store.save_settings(&desktop, &settings).unwrap();

    let back = Store::open(&dir).unwrap().load_settings(&desktop);
    assert_eq!(back, settings);
    let entries = back.entries();
    assert!(entries.contains(&("christmas".to_string(), Bool(false))));
    assert!(entries.contains(&("sleep.fallAsleepAfter".to_string(), Number(600.0))));
    // The unavailable feature's stored switch survived the save.
    assert!(
        fs::read_to_string(dir.join("settings.json"))
            .unwrap()
            .contains(&music)
    );
    assert!(entries.contains(&("music".to_string(), Bool(true))));

    // A file nobody can read is replaced, not left.
    fs::write(dir.join("settings.json"), "nope").unwrap();
    store.save_settings(&desktop, &settings).unwrap();
    assert_eq!(store.load_settings(&desktop), settings);
    drop(store);
    fs::remove_dir_all(&dir).unwrap();
}
