//! `Behavior/ModuleSettingsStore.swift`, on a `SettingsStorage` (the Mac's UserDefaults in the shell).

use super::module::{BehaviorModule, ModuleID};
use super::module_settings::{ModuleSettings, SettingKind, SettingValue};
use super::settings_storage::SettingsStorage;
use std::collections::HashSet;
use std::sync::Arc;

/// Keeps the person's module switches and options in their preferences: a switch under
/// `catav.<module>.on`, an option under `catav.<module>.<key>`. Only values the person set are
/// stored, so anything untouched follows the module's (possibly newer) default.
pub struct ModuleSettingsStore;

impl ModuleSettingsStore {
    /// Pre-phase-8 keys and where they live now: `(old, new, is_bool)`.
    pub const LEGACY_KEYS: [(&'static str, &'static str, bool); 10] = [
        ("catav.sleepDelay", "catav.sleep.fallAsleepAfter", false),
        ("catav.bedtimeEnabled", "catav.sleep.bedtime", true),
        ("catav.bedtimeStart", "catav.sleep.bedtimeStart", false),
        ("catav.bedtimeEnd", "catav.sleep.bedtimeEnd", false),
        ("catav.reactionsEnabled", "catav.reactions.on", true),
        (
            "catav.breakRemindersEnabled",
            "catav.breakReminders.on",
            true,
        ),
        ("catav.breakInterval", "catav.breakReminders.every", false),
        ("catav.purrEnabled", "catav.petting.purr", true),
        ("catav.purrVolume", "catav.petting.purrVolume", false),
        ("catav.popcornWhileWatching", "catav.popcorn.on", true),
    ];

    pub fn switch_key(id: ModuleID) -> String {
        format!("catav.{id}.on")
    }

    pub fn option_key(storage_key: &str) -> String {
        format!("catav.{storage_key}")
    }

    pub fn load(
        storage: &dyn SettingsStorage,
        modules: &[Arc<dyn BehaviorModule>],
    ) -> ModuleSettings {
        let mut s = ModuleSettings::new();
        for m in modules {
            if m.switchable() && storage.contains(&Self::switch_key(m.id())) {
                s.set_on(m.id(), storage.bool(&Self::switch_key(m.id())));
            }
            let settings = m.settings();
            for spec in &settings {
                let key = Self::option_key(&spec.storage_key);
                if !storage.contains(&key) {
                    continue;
                }
                match spec.default_value {
                    SettingValue::Bool(_) => {
                        s.set_spec(spec, SettingValue::Bool(storage.bool(&key)))
                    }
                    SettingValue::Number(_) => {
                        s.set_spec(spec, SettingValue::Number(storage.number(&key)))
                    }
                }
            }
            // A place's coordinates are stored beside its spec.
            for spec in &settings {
                let SettingKind::Location {
                    latitude,
                    longitude,
                } = spec.kind
                else {
                    continue;
                };
                for k in [latitude, longitude] {
                    let key = Self::option_key(&k.storage_key());
                    if storage.contains(&key) {
                        s.set(k, storage.number(&key));
                    }
                }
            }
        }
        s
    }

    pub fn save(
        settings: &ModuleSettings,
        storage: &mut dyn SettingsStorage,
        modules: &[Arc<dyn BehaviorModule>],
    ) {
        let switchable: HashSet<&'static str> = modules
            .iter()
            .filter(|m| m.switchable())
            .map(|m| m.id().name())
            .collect();
        for (key, value) in settings.entries() {
            let name = if switchable.contains(key.as_str()) {
                format!("catav.{key}.on")
            } else if key.contains('.') {
                Self::option_key(&key)
            } else {
                continue;
            };
            match value {
                SettingValue::Bool(b) => storage.set_bool(&name, b),
                SettingValue::Number(n) => storage.set_number(&name, n),
            }
        }
    }

    /// Copies pre-phase-8 values to their module keys, once: only where the module key is absent.
    /// The old keys stay, so an older build sharing these preferences keeps working.
    pub fn migrate_legacy_keys(storage: &mut dyn SettingsStorage) {
        for (old, new, is_bool) in Self::LEGACY_KEYS {
            if storage.contains(new) || !storage.contains(old) {
                continue;
            }
            if is_bool {
                let v = storage.bool(old);
                storage.set_bool(new, v);
            } else {
                let v = storage.number(old);
                storage.set_number(new, v);
            }
        }
    }
}
