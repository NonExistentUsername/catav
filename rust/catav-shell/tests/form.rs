//! Settings' model without a window: the sections the catalog generates for the desktop, the
//! changes and the one `apply` they take, and the files from another or newer version.

use SettingValue::{Bool, Number};
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::{ModuleSettings, SettingKind, SettingValue};
use catav_core::behavior::module_settings_store::ModuleSettingsStore;
use catav_core::behavior::settings_storage::{MemoryStorage, SettingsStorage};
use catav_core::modules::night_eyes::night_eyes_module::NightEyesModule;
use catav_core::modules::petting::petting_module::PettingModule;
use catav_core::modules::sleep::sleep_module::SleepModule;
use catav_draw::theme::{CatTheme, FurColor};
use catav_shell::app::Desktop;
use catav_shell::form::{Change, Effects, UNAVAILABLE, apply};
use catav_shell::prefs::{AppPrefs, CatSize};
use catav_shell::settings::FileStorage;
use serde_json::{Value, json};

fn applied(change: Change) -> (Effects, AppPrefs, ModuleSettings) {
    let desktop = Desktop::new();
    let mut prefs = AppPrefs::desktop();
    let mut modules = desktop.load_settings(&MemoryStorage::new());
    let effects = apply(&desktop, &mut prefs, &mut modules, &change);
    (effects, prefs, modules)
}

fn spec(module: ModuleID, name: &'static str, value: SettingValue) -> Change {
    Change::Spec {
        module,
        name,
        value,
    }
}

#[test]
fn unknown_prefs_keys_survive_a_save() {
    let file = r#"{"catav.future":1,"catav.size":"small"}"#;
    let mut prefs = AppPrefs::from_json(file, AppPrefs::desktop());
    assert_eq!(prefs.size, CatSize::Small);
    let desktop = Desktop::new();
    let mut modules = ModuleSettings::new();
    apply(
        &desktop,
        &mut prefs,
        &mut modules,
        &Change::Size(CatSize::Medium),
    );
    let saved: Value = serde_json::from_str(&prefs.to_json_over(file)).unwrap();
    assert_eq!(saved["catav.future"], json!(1));
    assert_eq!(saved["catav.size"], json!("medium"));
    // Every key this version knows is there; an unset anchor is gone.
    assert_eq!(saved["catav.catVisible"], json!(true));
    assert_eq!(saved["catav.isoKeyboard"], json!(false));
    let again = prefs.to_json_over(&prefs.to_json_over(file));
    assert_eq!(serde_json::from_str::<Value>(&again).unwrap(), saved);
    // A file nobody can read is an empty one.
    for bad in ["", "nope", "[1]"] {
        let saved: Value = serde_json::from_str(&prefs.to_json_over(bad)).unwrap();
        assert_eq!(saved["catav.size"], json!("medium"), "over {bad:?}");
    }
    // A removed display doesn't linger from the old file.
    prefs.display_id = None;
    let over = prefs.to_json_over(r#"{"catav.displayID":3}"#);
    assert!(!over.contains("displayID"));
}

#[test]
fn a_bad_value_falls_back() {
    let prefs = AppPrefs::from_json(
        r#"{"catav.size":42,"catav.catVisible":false,"catav.isoKeyboard":"yes"}"#,
        AppPrefs::desktop(),
    );
    assert_eq!(prefs.size, CatSize::Large, "the desktop's default");
    assert!(!prefs.cat_visible, "the other keys still load");
    assert!(!prefs.iso_keyboard);

    // A module option of the wrong type reads as its default; the others still load.
    let dir = std::env::temp_dir().join(format!("catav-form-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("settings.json");
    std::fs::write(
        &path,
        r#"{"catav.sleep.fallAsleepAfter":"soon","catav.sleep.bedtime":[1],"catav.christmas.on":false}"#,
    )
    .unwrap();
    let storage = FileStorage::open(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    let desktop = Desktop::new();
    let modules = desktop.load_settings(&storage);
    assert_eq!(modules.get(SleepModule::FALL_ASLEEP_AFTER), 120.0);
    assert!(modules.get(SleepModule::BEDTIME));
    assert!(!modules.is_on_id(ModuleID::CHRISTMAS, true));
}

#[test]
fn an_unavailable_module_keeps_its_stored_switch() {
    let desktop = Desktop::new();
    let mut storage = MemoryStorage::new();
    storage.set_bool(&ModuleSettingsStore::switch_key(ModuleID::MUSIC), true);
    let mut modules = desktop.load_settings(&storage);
    let sections = desktop.sections(&modules);
    let music = sections.iter().find(|s| s.id == ModuleID::MUSIC).unwrap();
    assert!(!music.available);
    assert!(!music.on, "the cat sees it as off");
    assert_eq!(music.stored_on, Some(true));
    assert_eq!(UNAVAILABLE, "Not available on this system");

    // A change to another feature saves the stored switch as it was.
    apply(
        &desktop,
        &mut AppPrefs::desktop(),
        &mut modules,
        &Change::Module {
            id: ModuleID::CHRISTMAS,
            on: false,
        },
    );
    let mut out = MemoryStorage::new();
    ModuleSettingsStore::save(&modules, &mut out, desktop.catalog().modules());
    assert!(out.bool(&ModuleSettingsStore::switch_key(ModuleID::MUSIC)));
    // And one the person never set has no stored switch.
    let sections = desktop.sections(&ModuleSettings::new());
    let popcorn = sections.iter().find(|s| s.id == ModuleID::POPCORN).unwrap();
    assert_eq!(popcorn.stored_on, None);
}

#[test]
fn every_change_has_its_effects() {
    let none = Effects::default();
    let switch = Effects {
        config: true,
        save_settings: true,
        senses: true,
        ..none
    };
    let prefs_only = Effects {
        save_prefs: true,
        ..none
    };
    let theme = CatTheme {
        fur: FurColor::ALL[1],
        ..CatTheme::INK
    };

    let (e, prefs, _) = applied(Change::Size(CatSize::Small));
    assert_eq!(
        e,
        Effects {
            size: true,
            ..prefs_only
        }
    );
    assert_eq!(prefs.size, CatSize::Small);

    let (e, prefs, _) = applied(Change::Theme(theme));
    assert_eq!(
        e,
        Effects {
            theme: true,
            ..prefs_only
        }
    );
    assert_eq!(prefs.theme, theme);

    let (e, prefs, _) = applied(Change::ShowPopups(true));
    assert_eq!(
        e,
        Effects {
            popups: true,
            ..prefs_only
        }
    );
    assert!(prefs.show_key_popups);

    let (e, _, modules) = applied(Change::Module {
        id: ModuleID::CHRISTMAS,
        on: false,
    });
    assert_eq!(e, switch);
    assert!(!modules.is_on_id(ModuleID::CHRISTMAS, true));

    // Sleep's options and switch also move bedtime.
    let sleep = Effects {
        bedtime: true,
        ..switch
    };
    let (e, _, modules) = applied(spec(ModuleID::SLEEP, "bedtimeStart", Number(1200.0)));
    assert_eq!(e, sleep);
    assert_eq!(modules.get(SleepModule::BEDTIME_START), 1200.0);
    let (e, ..) = applied(Change::Module {
        id: ModuleID::SLEEP,
        on: false,
    });
    assert_eq!(e, sleep);
    let (e, ..) = applied(spec(ModuleID::SLEEP, "fallAsleepAfter", Number(600.0)));
    assert_eq!(e, sleep);
    let (e, ..) = applied(spec(ModuleID::ROUTINES, "often", Number(2.0)));
    assert_eq!(e, switch);

    let (e, _, modules) = applied(Change::ClearLocation {
        module: ModuleID::NIGHT_EYES,
    });
    assert_eq!(e, switch);
    assert_eq!(modules.get(NightEyesModule::LATITUDE), 0.0);

    let (e, prefs, _) = applied(Change::Visible(false));
    assert_eq!(
        e,
        Effects {
            visible: Some(false),
            ..prefs_only
        }
    );
    assert!(!prefs.cat_visible);

    let (e, prefs, _) = applied(Change::Paused(true));
    assert_eq!(
        e,
        Effects {
            config: true,
            ..prefs_only
        }
    );
    assert!(prefs.mirroring_paused);

    let (e, prefs, _) = applied(Change::IsoKeyboard);
    assert_eq!(
        e,
        Effects {
            layout: true,
            ..prefs_only
        }
    );
    assert!(prefs.iso_keyboard);

    let (e, prefs, _) = applied(Change::OnboardingDone);
    assert_eq!(e, prefs_only);
    assert!(prefs.onboarding_done);
}

#[test]
fn a_change_the_catalog_doesnt_take_changes_nothing() {
    for change in [
        spec(ModuleID::SLEEP, "nope", Bool(true)),
        spec(ModuleID::SLEEP, "bedtime", Number(1.0)),
        spec(ModuleID::SLEEP, "fallAsleepAfter", Bool(true)),
        spec(ModuleID::SLEEP, "fallAsleepAfter", Number(f64::NAN)),
        spec(ModuleID::SLEEP, "fallAsleepAfter", Number(1e12)),
        // The purr options aren't on the desktop.
        spec(ModuleID::PETTING, "purr", Bool(true)),
        Change::Module {
            id: ModuleID::CORE,
            on: false,
        },
        Change::ClearLocation {
            module: ModuleID::SLEEP,
        },
    ] {
        let (e, _, modules) = applied(change.clone());
        assert_eq!(e, Effects::default(), "{change:?}");
        assert_eq!(modules, Desktop::new().load_settings(&MemoryStorage::new()));
    }
}

#[test]
fn petting_has_no_purr_on_the_desktop() {
    let desktop = Desktop::new();
    let sections = desktop.sections(&ModuleSettings::new());
    let petting = sections.iter().find(|s| s.id == ModuleID::PETTING).unwrap();
    assert!(petting.specs.is_empty());
    assert_eq!(petting.previews.len(), 1, "the preview stays");

    // The Mac's options are unchanged.
    use catav_core::behavior::module::BehaviorModule;
    let mac = PettingModule.settings();
    let names: Vec<_> = mac.iter().map(|s| s.name).collect();
    assert_eq!(names, ["purr", "purrVolume"]);
    assert_eq!(
        PettingModule.settings_on(catav_core::platform::Platform::Mac),
        mac
    );
}

#[test]
fn sections_follow_the_catalog_order() {
    let desktop = Desktop::new();
    let sections = desktop.sections(&ModuleSettings::new());
    let ids: Vec<_> = sections.iter().map(|s| s.id).collect();
    let order: Vec<_> = desktop
        .catalog()
        .settings_order()
        .iter()
        .map(|m| m.id())
        .collect();
    assert_eq!(ids, order);
    assert_eq!(ids.len(), 16);
    assert_eq!(ids[0], ModuleID::SLEEP);

    let unavailable: Vec<_> = sections
        .iter()
        .filter(|s| !s.available)
        .map(|s| s.id)
        .collect();
    assert_eq!(
        unavailable,
        [
            ModuleID::POPCORN,
            ModuleID::MUSIC,
            ModuleID::KEYBOARD_BACKLIGHT
        ]
    );
    let sleep = &sections[0];
    assert_eq!(sleep.title, "Sleep");
    assert!(sleep.on);
    assert_eq!(sleep.stored_on, None);
    assert_eq!(sleep.previews.len(), 2);
    assert!(sleep.specs.iter().any(|s| s.name == "bedtimeStart"));
    // Breaks are off until the person turns them on; the desktop words its options.
    let breaks = sections
        .iter()
        .find(|s| s.id == ModuleID::BREAK_REMINDERS)
        .unwrap();
    assert!(!breaks.on);
    let night = sections
        .iter()
        .find(|s| s.id == ModuleID::NIGHT_EYES)
        .unwrap();
    assert!(
        night
            .specs
            .iter()
            .any(|s| matches!(s.kind, SettingKind::Location { .. }))
    );
}
