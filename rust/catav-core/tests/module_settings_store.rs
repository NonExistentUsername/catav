//! `CatKitTests/ModuleSettingsStoreTests.swift`, on an in-memory `SettingsStorage` (the Mac's
//! UserDefaults stays in the shell). `optionsKnowTheirModuleAndKey`, `untypedAccessMatchesTyped`
//! and `bedtimeFollowsSleepOptions` need `SleepModule`'s options (Task 8); `legacyValuesCarryOver`
//! also needs `PopcornModule` (Task 9). They're ledgered for those tasks.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::catalog_builder::CatalogBuilder;
use catav_core::behavior::module::{BehaviorModule, ModuleID};
use catav_core::behavior::module_settings::{
    ModuleSettings, SettingKind, SettingSpec, SettingValue,
};
use catav_core::behavior::module_settings_store::ModuleSettingsStore;
use catav_core::behavior::settings_storage::{MemoryStorage, SettingsStorage};
use catav_core::modules::break_reminders::break_reminders_module::BreakRemindersModule;
use catav_core::modules::petting::petting_module::PettingModule;
use catav_core::modules::sleep::sleep_module::SleepModule;
use std::sync::Arc;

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
#[ignore = "needs sleep, petting, breakReminders (Task 8)"]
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

/// Stands in for a module's declared options (the real Sleep and Petting modules arrive in Task 8).
struct Options {
    id: ModuleID,
    settings: fn() -> Vec<SettingSpec>,
}

impl BehaviorModule for Options {
    fn id(&self) -> ModuleID {
        self.id
    }

    fn title(&self) -> &'static str {
        self.id.name()
    }

    fn summary(&self) -> &'static str {
        "Test-only."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        (self.settings)()
    }

    fn register(&self, _catalog: &mut CatalogBuilder) {}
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

    let modules: Vec<Arc<dyn BehaviorModule>> = vec![
        Arc::new(Options {
            id: ModuleID::SLEEP,
            settings: || {
                vec![SettingSpec::number(
                    SleepModule::FALL_ASLEEP_AFTER,
                    "Fall asleep after",
                    SettingKind::Choice(vec![("2 minutes", 120.0), ("5 minutes", 300.0)]),
                )]
            },
        }),
        Arc::new(Options {
            id: ModuleID::PETTING,
            settings: || vec![SettingSpec::toggle(PettingModule::PURR, "Purr when petted")],
        }),
    ];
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
