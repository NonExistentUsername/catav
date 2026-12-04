//! Settings: an untrusted key-value map checked against the catalog (what `catav_set_config`
//! and the settings JSON take), and the desktop's settings file, read with UserDefaults' rules.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::{ModuleSettings, SettingValue};
use catav_core::behavior::module_settings_store::ModuleSettingsStore;
use catav_core::behavior::settings_storage::SettingsStorage;
use catav_core::modules::sleep::sleep_module::SleepModule;
use catav_shell::settings::{FileStorage, SettingsError, settings_from_map, write_atomic};
use std::fs;
use std::path::PathBuf;

fn map(entries: &[(&str, SettingValue)]) -> Result<ModuleSettings, SettingsError> {
    settings_from_map(
        entries.iter().map(|(k, v)| (*k, *v)),
        &BehaviorCatalog::standard(),
    )
}

#[test]
fn a_map_of_switches_options_and_coordinates_is_taken() {
    use SettingValue::{Bool, Number};
    let s = map(&[
        ("sleep", Bool(false)),
        ("sleep.fallAsleepAfter", Number(600.0)),
        ("sleep.bedtime", Bool(true)),
        ("nightEyes.latitude", Number(48.9)),
    ])
    .unwrap();
    assert!(!s.is_on(&SleepModule));
    let entries = s.entries();
    let get = |k: &str| entries.iter().find(|(key, _)| key == k).map(|(_, v)| *v);
    assert_eq!(get("sleep"), Some(Bool(false)));
    assert_eq!(get("sleep.fallAsleepAfter"), Some(Number(600.0)));
    assert_eq!(get("sleep.bedtime"), Some(Bool(true)));
    assert_eq!(get("nightEyes.latitude"), Some(Number(48.9)));
    assert_eq!(map(&[]).unwrap(), ModuleSettings::new());
}

/// One bad entry refuses the whole map, saying which and why.
#[test]
fn one_bad_entry_refuses_the_map() {
    use SettingValue::{Bool, Number};
    let ok = ("sleep", Bool(true));
    assert_eq!(
        map(&[ok, ("nope", Bool(true))]),
        Err(SettingsError::UnknownKey("nope".into()))
    );
    assert_eq!(
        map(&[ok, ("sleep", Number(1.0))]),
        Err(SettingsError::WrongType("sleep".into()))
    );
    assert_eq!(
        map(&[("sleep.bedtime", Number(1.0))]),
        Err(SettingsError::WrongType("sleep.bedtime".into()))
    );
    assert_eq!(
        map(&[("sleep.fallAsleepAfter", Bool(true))]),
        Err(SettingsError::WrongType("sleep.fallAsleepAfter".into()))
    );
    assert_eq!(
        map(&[("core", Bool(true))]),
        Err(SettingsError::NotSwitchable("core".into()))
    );
    for n in [f64::NAN, f64::INFINITY, 1e9 + 1.0, -2e9] {
        assert_eq!(
            map(&[("sleep.fallAsleepAfter", Number(n))]),
            Err(SettingsError::OutOfRange("sleep.fallAsleepAfter".into())),
            "{n}"
        );
        assert_eq!(
            map(&[("nightEyes.longitude", Number(n))]),
            Err(SettingsError::OutOfRange("nightEyes.longitude".into()))
        );
    }
    assert!(map(&[("sleep.fallAsleepAfter", Number(-1e9))]).is_ok());
}

/// A fresh path in the temp directory, removed (with its temp file) when dropped.
struct TempPath(PathBuf);

impl TempPath {
    fn new(name: &str) -> TempPath {
        let path = std::env::temp_dir().join(format!(
            "catav-shell-{}-{}-{name}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        TempPath(path)
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

#[test]
fn file_storage_round_trips_and_coerces() {
    let path = TempPath::new("settings.json");
    // No file yet: empty, nothing stored, UserDefaults' zero values.
    let mut s = FileStorage::open(&path.0).unwrap();
    assert!(!s.contains("catav.sleep.on"));
    assert!(!s.bool("catav.sleep.on"));
    assert_eq!(s.number("catav.sleep.fallAsleepAfter"), 0.0);

    s.set_bool("catav.sleep.on", false);
    s.set_bool("catav.purr.on", true);
    s.set_number("catav.sleep.fallAsleepAfter", 600.0);
    s.set_number("catav.slider", 0.1 + 0.2);
    s.set_number("catav.zero", 0.0);
    s.set_number("catav.gone", 1.0);
    s.remove("catav.gone");
    s.save().unwrap();
    assert!(
        !path
            .0
            .with_file_name(format!(
                "{}.tmp",
                path.0.file_name().unwrap().to_string_lossy()
            ))
            .exists()
    );

    let r = FileStorage::open(&path.0).unwrap();
    assert_eq!(r.path(), path.0.as_path());
    // Only what was set is there: `contains` is honest.
    for key in [
        "catav.sleep.on",
        "catav.purr.on",
        "catav.sleep.fallAsleepAfter",
        "catav.slider",
        "catav.zero",
    ] {
        assert!(r.contains(key), "{key}");
    }
    assert!(!r.contains("catav.gone"));
    assert!(!r.contains("catav.other"));
    assert!(!r.bool("catav.sleep.on"));
    assert!(r.bool("catav.purr.on"));
    assert_eq!(r.number("catav.sleep.fallAsleepAfter"), 600.0);
    assert_eq!(
        r.number("catav.slider"),
        0.1 + 0.2,
        "the f64 that was written"
    );
    // UserDefaults' coercions: a number's bool is `!= 0`, a bool's number 1 or 0.
    assert!(r.bool("catav.sleep.fallAsleepAfter"));
    assert!(!r.bool("catav.zero"));
    assert_eq!(r.number("catav.purr.on"), 1.0);
    assert_eq!(r.number("catav.sleep.on"), 0.0);
}

/// The file through the core's store: what `save` writes, `load` reads back.
#[test]
fn module_settings_survive_the_file() {
    let catalog = BehaviorCatalog::standard();
    let path = TempPath::new("modules.json");
    let mut settings = ModuleSettings::new();
    settings.set_on(ModuleID::SLEEP, false);
    settings.set(SleepModule::BEDTIME, true);
    let mut s = FileStorage::new(&path.0);
    ModuleSettingsStore::save(&settings, &mut s, catalog.modules());
    s.save().unwrap();
    let loaded = ModuleSettingsStore::load(&FileStorage::open(&path.0).unwrap(), catalog.modules());
    assert_eq!(loaded, settings);
}

/// A hand-edited file: values that are neither a switch nor a number within ±1e9 read as not
/// stored (their default); a file that isn't a JSON object is an error, left alone.
#[test]
fn a_hand_edited_file_is_read_with_the_bounds() {
    let path = TempPath::new("edited.json");
    fs::write(
        &path.0,
        r#"{"catav.a": "yes", "catav.b": null, "catav.c": 1e300, "catav.d": -5, "catav.e": [1], "catav.f": true}"#,
    )
    .unwrap();
    let s = FileStorage::open(&path.0).unwrap();
    for key in ["catav.a", "catav.b", "catav.c", "catav.e"] {
        assert!(!s.contains(key), "{key}");
    }
    assert_eq!(s.number("catav.d"), -5.0);
    assert!(s.bool("catav.f"));

    for bad in ["not json", "[1, 2]", "3"] {
        fs::write(&path.0, bad).unwrap();
        let err = FileStorage::open(&path.0).expect_err(bad);
        assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    }
    assert_eq!(fs::read_to_string(&path.0).unwrap(), "3", "left alone");
}

#[test]
fn write_atomic_replaces_the_file_whole() {
    let path = TempPath::new("atomic.txt");
    write_atomic(&path.0, b"first").unwrap();
    write_atomic(&path.0, b"second").unwrap();
    assert_eq!(fs::read_to_string(&path.0).unwrap(), "second");
    let dir = path.0.parent().unwrap();
    let name = path.0.file_name().unwrap().to_string_lossy().into_owned();
    let leftovers = fs::read_dir(dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with(&name) && n != name
        })
        .count();
    assert_eq!(leftovers, 0, "no temp file left");
}
