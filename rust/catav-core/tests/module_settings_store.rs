//! `CatKitTests/ModuleSettingsStoreTests.swift`, on an in-memory `SettingsStorage` (the Mac's
//! UserDefaults stays in the shell).

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module::{BehaviorModule, ModuleID};
use catav_core::behavior::module_settings::{ModuleSettings, SettingValue};
use catav_core::behavior::module_settings_store::ModuleSettingsStore;
use catav_core::behavior::settings_storage::{MemoryStorage, SettingsStorage};
use catav_core::modules::break_reminders::break_reminders_module::BreakRemindersModule;
use catav_core::modules::petting::petting_module::PettingModule;
use catav_core::modules::popcorn::popcorn_module::PopcornModule;
use catav_core::modules::sleep::sleep_module::SleepModule;

#[test]
fn options_know_their_module_and_key() {
    let spec = &SleepModule.settings()[0];
    assert_eq!(spec.module, ModuleID::SLEEP);
    assert_eq!(spec.storage_key, "sleep.fallAsleepAfter");
}

#[test]
fn untyped_access_matches_typed() {
    let spec = &SleepModule.settings()[0];
    let mut s = ModuleSettings::new();
    assert_eq!(s.get_spec(spec), SettingValue::Number(120.0));
    s.set_spec(spec, SettingValue::Number(300.0));
    assert_eq!(s.get(SleepModule::FALL_ASLEEP_AFTER), 300.0);
}

#[test]
fn legacy_values_carry_over() {
    // Review Focus 1
    let modules = BehaviorCatalog::standard_modules();
    let mut d = MemoryStorage::new();
    d.set_number("catav.sleepDelay", 300.0);
    d.set_bool("catav.bedtimeEnabled", false);
    d.set_number("catav.bedtimeStart", 1320.0);
    d.set_number("catav.bedtimeEnd", 420.0);
    d.set_bool("catav.reactionsEnabled", false);
    d.set_bool("catav.breakRemindersEnabled", true);
    d.set_number("catav.breakInterval", 1500.0);
    d.set_bool("catav.purrEnabled", true);
    d.set_number("catav.purrVolume", 0.8);
    d.set_bool("catav.popcornWhileWatching", false);
    ModuleSettingsStore::migrate_legacy_keys(&mut d);
    let s = ModuleSettingsStore::load(&d, &modules);
    let mut c = BrainConfig::new();
    c.modules = s.clone();
    assert_eq!(c.sleep_delay(), 300.0);
    assert!(!c.reactions_enabled());
    assert_eq!(c.break_reminder(), Some(1500.0));
    assert!(s.get(PettingModule::PURR));
    assert_eq!(s.get(PettingModule::PURR_VOLUME), 0.8);
    assert!(!s.get(SleepModule::BEDTIME));
    assert_eq!(s.get(SleepModule::BEDTIME_START), 1320.0);
    assert_eq!(s.get(SleepModule::BEDTIME_END), 420.0);
    assert!(!s.is_on(&PopcornModule));
}

#[test]
fn migration_never_overwrites_and_keeps_old_keys() {
    // Review Focus 1
    let mut d = MemoryStorage::new();
    d.set_number("catav.sleep.fallAsleepAfter", 60.0);
    d.set_number("catav.sleepDelay", 300.0);
    ModuleSettingsStore::migrate_legacy_keys(&mut d);
    assert_eq!(d.number("catav.sleep.fallAsleepAfter"), 60.0);
    assert!(d.contains("catav.sleepDelay"));
}

#[test]
fn save_then_load_round_trips() {
    // Review Focus 2 and 4
    let modules = BehaviorCatalog::standard_modules();
    let mut d = MemoryStorage::new();
    let mut s = ModuleSettings::new();
    s.set(SleepModule::FALL_ASLEEP_AFTER, 45.0); // not a declared choice
    s.set(PettingModule::PURR, false);
    s.set(PettingModule::PURR_VOLUME, 0.3); // kept while hidden
    s.set_on(ModuleID::BREAK_REMINDERS, true);
    s.set(BreakRemindersModule::EVERY, 1500.0);
    ModuleSettingsStore::save(&s, &mut d, &modules);
    assert_eq!(ModuleSettingsStore::load(&d, &modules), s);
    assert!(!d.contains("catav.sleep.bedtime")); // untouched options aren't stored
}

/// Review Focus 4: the Mac's saved settings load through these exact strings.
#[test]
fn settings_keys_match_swift() {
    assert_eq!(
        ModuleSettingsStore::switch_key(ModuleID::SLEEP),
        "catav.sleep.on"
    );
    assert_eq!(
        ModuleSettingsStore::option_key("sleep.fallAsleepAfter"),
        "catav.sleep.fallAsleepAfter"
    );
    assert_eq!(
        ModuleSettingsStore::LEGACY_KEYS,
        [
            ("catav.sleepDelay", "catav.sleep.fallAsleepAfter", false),
            ("catav.bedtimeEnabled", "catav.sleep.bedtime", true),
            ("catav.bedtimeStart", "catav.sleep.bedtimeStart", false),
            ("catav.bedtimeEnd", "catav.sleep.bedtimeEnd", false),
            ("catav.reactionsEnabled", "catav.reactions.on", true),
            (
                "catav.breakRemindersEnabled",
                "catav.breakReminders.on",
                true
            ),
            ("catav.breakInterval", "catav.breakReminders.every", false),
            ("catav.purrEnabled", "catav.petting.purr", true),
            ("catav.purrVolume", "catav.petting.purrVolume", false),
            ("catav.popcornWhileWatching", "catav.popcorn.on", true),
        ]
    );

    let mut d = MemoryStorage::new();
    d.set_number("catav.sleepDelay", 300.0);
    d.set_bool("catav.purrEnabled", false);
    ModuleSettingsStore::migrate_legacy_keys(&mut d);
    assert_eq!(d.number("catav.sleep.fallAsleepAfter"), 300.0);
    assert!(d.contains("catav.petting.purr") && !d.bool("catav.petting.purr"));

    let modules = BehaviorCatalog::standard_modules();
    let s = ModuleSettingsStore::load(&d, &modules);
    assert_eq!(s.get(SleepModule::FALL_ASLEEP_AFTER), 300.0);
    assert!(!s.get(PettingModule::PURR));
    // Both were read from storage, not left at their defaults.
    let entries = s.entries();
    assert!(entries.contains(&(
        "sleep.fallAsleepAfter".to_string(),
        SettingValue::Number(300.0)
    )));
    assert!(entries.contains(&("petting.purr".to_string(), SettingValue::Bool(false))));
}

#[test]
fn bedtime_follows_sleep_options() {
    // Review Focus 3
    let mut s = ModuleSettings::new();
    assert!(SleepModule::is_bedtime(&s, 1410));
    assert!(SleepModule::is_bedtime(&s, 120));
    assert!(!SleepModule::is_bedtime(&s, 720));
    s.set(SleepModule::BEDTIME, false);
    assert!(!SleepModule::is_bedtime(&s, 1410));
    s.set(SleepModule::BEDTIME, true);
    s.set_on(ModuleID::SLEEP, false);
    assert!(!SleepModule::is_bedtime(&s, 1410));
    s.set_on(ModuleID::SLEEP, true);
    s.set(SleepModule::BEDTIME_START, 600.0);
    s.set(SleepModule::BEDTIME_END, 900.0);
    assert!(SleepModule::is_bedtime(&s, 700));
    assert!(!SleepModule::is_bedtime(&s, 1000));
}

#[test]
fn memory_storage_coerces_as_user_defaults_does() {
    let mut d = MemoryStorage::new();
    d.set_number("n", 2.5);
    d.set_bool("b", true);
    assert!(d.bool("n") && d.number("b") == 1.0);
    d.set_number("zero", 0.0);
    d.set_bool("off", false);
    assert!(!d.bool("zero") && d.number("off") == 0.0);
    assert!(!d.contains("missing") && !d.bool("missing") && d.number("missing") == 0.0);
    d.remove("n");
    assert!(!d.contains("n"));
}
