//! The person's module settings in their preferences, with no cat (the contract's "Settings"):
//! `ModuleSettingsStore` reading and writing a snapshot of the shell's UserDefaults, and Sleep's
//! bedtime. The shell takes a snapshot, applies the writes and removes it gets back, and never
//! decides a key itself.

use crate::json::{self, SettingJson};
use crate::{owned_c_string, utf8};
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::module_settings::SettingValue;
use catav_core::behavior::module_settings_store::ModuleSettingsStore;
use catav_core::behavior::settings_storage::{MemoryStorage, SettingsStorage};
use catav_core::modules::sleep::sleep_module::SleepModule;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::c_char;
use std::ptr;

/// Preferences as the snapshot shows them, read with UserDefaults' rules (`MemoryStorage`),
/// keeping what the store writes and removes for the shell to apply.
#[derive(Default)]
struct Recorded {
    storage: MemoryStorage,
    writes: BTreeMap<String, SettingValue>,
    removes: BTreeSet<String>,
}

impl Recorded {
    /// The snapshot `{"<key>":bool|number,…}`, or `None` if it isn't one. A number the core
    /// would refuse in `Settings` (beyond ±1e9) counts as not stored, so it reads as the default.
    fn snapshot(json: &str) -> Option<Recorded> {
        let values: BTreeMap<String, SettingJson> = serde_json::from_str(json).ok()?;
        let mut storage = MemoryStorage::new();
        for (key, value) in values {
            match value {
                SettingJson::Bool(b) => storage.set_bool(&key, b),
                number => {
                    if let Some(n) = json::number(number) {
                        storage.set_number(&key, n);
                    }
                }
            }
        }
        Some(Recorded {
            storage,
            ..Recorded::default()
        })
    }

    fn writes(&self) -> Value {
        let writes: Map<String, Value> = self
            .writes
            .iter()
            .map(|(key, v)| (key.clone(), json::setting_value(*v)))
            .collect();
        Value::Object(writes)
    }
}

impl SettingsStorage for Recorded {
    fn contains(&self, key: &str) -> bool {
        self.storage.contains(key)
    }

    fn bool(&self, key: &str) -> bool {
        self.storage.bool(key)
    }

    fn number(&self, key: &str) -> f64 {
        self.storage.number(key)
    }

    fn set_bool(&mut self, key: &str, v: bool) {
        self.storage.set_bool(key, v);
        self.removes.remove(key);
        self.writes.insert(key.to_string(), SettingValue::Bool(v));
    }

    fn set_number(&mut self, key: &str, v: f64) {
        self.storage.set_number(key, v);
        self.removes.remove(key);
        self.writes.insert(key.to_string(), SettingValue::Number(v));
    }

    fn remove(&mut self, key: &str) {
        self.storage.remove(key);
        self.writes.remove(key);
        self.removes.insert(key.to_string());
    }
}

/// The person's settings from a snapshot of their preferences (every `catav.*` UserDefaults key
/// with a Bool or number value), the pre-phase-8 keys migrated first, as CatKit's
/// `migrateLegacyKeys` then `load` do: `{"settings":Settings,"writes":{key:value},
/// "removes":[key]}`. The shell applies the writes (the migration's copies; the old keys stay)
/// and removes. NULL if the snapshot isn't an object of switches and numbers. The caller frees
/// the reply.
///
/// # Safety
///
/// `snapshot_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_settings_load(snapshot_json: *const c_char) -> *mut c_char {
    // SAFETY: the caller's contract.
    let Some(mut stored) = unsafe { utf8(snapshot_json) }.and_then(Recorded::snapshot) else {
        return ptr::null_mut();
    };
    ModuleSettingsStore::migrate_legacy_keys(&mut stored);
    let catalog = BehaviorCatalog::standard();
    let settings = ModuleSettingsStore::load(&stored, catalog.modules());
    let reply = json!({
        "settings": json::settings_value(&settings),
        "writes": stored.writes(),
        "removes": stored.removes.iter().collect::<Vec<_>>(),
    });
    owned_c_string(&reply.to_string())
}

/// What saving `Settings` writes to the preferences, as `ModuleSettingsStore::save` does:
/// `{"writes":{key:value}}`, a switch under `catav.<module>.on` and an option under
/// `catav.<module>.<name>`, only for the values set. NULL on bad `Settings`. The caller frees it.
///
/// # Safety
///
/// `settings_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_settings_save(settings_json: *const c_char) -> *mut c_char {
    let catalog = BehaviorCatalog::standard();
    // SAFETY: the caller's contract.
    let Some(settings) = unsafe { utf8(settings_json) }.and_then(|j| json::settings(j, &catalog))
    else {
        return ptr::null_mut();
    };
    let mut written = Recorded::default();
    ModuleSettingsStore::save(&settings, &mut written, catalog.modules());
    owned_c_string(&json!({ "writes": written.writes() }).to_string())
}

/// Whether it's bedtime at `minute` of the day (`SleepModule::is_bedtime`): Sleep and Bedtime on
/// and inside From–To. False on bad `Settings`.
///
/// # Safety
///
/// `settings_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_is_bedtime(settings_json: *const c_char, minute: i32) -> bool {
    let catalog = BehaviorCatalog::standard();
    // SAFETY: the caller's contract.
    unsafe { utf8(settings_json) }
        .and_then(|j| json::settings(j, &catalog))
        .is_some_and(|s| SleepModule::is_bedtime(&s, i64::from(minute)))
}
