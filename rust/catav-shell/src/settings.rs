//! The person's module settings from outside the core: an untrusted key-value map checked
//! against the catalog (moved from `catav-ffi`'s `json.rs`), and [`FileStorage`], the desktop's
//! settings file read and written with UserDefaults' rules.

use crate::bounds::bounded;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::module_settings::{
    ModuleSettings, SettingKind, SettingSpec, SettingValue,
};
use catav_core::behavior::settings_storage::SettingsStorage;
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Why a settings map was refused (the whole map: a refused map changes nothing).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SettingsError {
    /// No module, option or place coordinate has this key.
    UnknownKey(String),
    /// A switch given a number, or an option given the other type.
    WrongType(String),
    /// A module that can't be switched (the core).
    NotSwitchable(String),
    /// A number that isn't finite or is beyond ±1e9.
    OutOfRange(String),
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SettingsError::UnknownKey(k) => write!(f, "no setting is called {k:?}"),
            SettingsError::WrongType(k) => write!(f, "{k:?} has a value of the wrong type"),
            SettingsError::NotSwitchable(k) => write!(f, "{k:?} can't be switched"),
            SettingsError::OutOfRange(k) => write!(f, "{k:?} is out of range"),
        }
    }
}

impl std::error::Error for SettingsError {}

/// The settings a key-value map names (`Settings` JSON, a settings file's entries): a switch
/// for each switchable module named by its id, an option for each storage key a module declares
/// (a place's coordinates included), each of its type, numbers within ±1e9. One entry the
/// catalog doesn't take refuses the whole map. A feature the catalog's computer can't serve
/// reads as off (its switch is kept).
pub fn settings_from_map<'a>(
    map: impl IntoIterator<Item = (&'a str, SettingValue)>,
    catalog: &BehaviorCatalog,
) -> Result<ModuleSettings, SettingsError> {
    let mut settings = ModuleSettings::new();
    settings.set_availability(catalog.availability().clone());
    for (key, value) in map {
        set_entry(&mut settings, catalog, key, value)?;
    }
    Ok(settings)
}

fn set_entry(
    settings: &mut ModuleSettings,
    catalog: &BehaviorCatalog,
    key: &str,
    value: SettingValue,
) -> Result<(), SettingsError> {
    for module in catalog.modules() {
        if module.id().name() == key {
            let SettingValue::Bool(on) = value else {
                return Err(SettingsError::WrongType(key.to_string()));
            };
            if !module.switchable() {
                return Err(SettingsError::NotSwitchable(key.to_string()));
            }
            settings.set_on(module.id(), on);
            return Ok(());
        }
        for spec in module.settings() {
            if spec.storage_key == key {
                settings.set_spec(&spec, spec_value(&spec, key, value)?);
                return Ok(());
            }
            if let SettingKind::Location {
                latitude,
                longitude,
            } = spec.kind
            {
                for coordinate in [latitude, longitude] {
                    if coordinate.storage_key() == key {
                        settings.set(coordinate, number(key, value)?);
                        return Ok(());
                    }
                }
            }
        }
    }
    Err(SettingsError::UnknownKey(key.to_string()))
}

/// `value` as `spec`'s type.
fn spec_value(
    spec: &SettingSpec,
    key: &str,
    value: SettingValue,
) -> Result<SettingValue, SettingsError> {
    match (spec.default_value, value) {
        (SettingValue::Bool(_), SettingValue::Bool(b)) => Ok(SettingValue::Bool(b)),
        (SettingValue::Number(_), value) => number(key, value).map(SettingValue::Number),
        _ => Err(SettingsError::WrongType(key.to_string())),
    }
}

/// A setting's number: finite, within ±1e9.
fn number(key: &str, value: SettingValue) -> Result<f64, SettingsError> {
    match value {
        SettingValue::Number(n) => {
            bounded(n).ok_or_else(|| SettingsError::OutOfRange(key.to_string()))
        }
        SettingValue::Bool(_) => Err(SettingsError::WrongType(key.to_string())),
    }
}

// MARK: - The settings file

/// A `SettingsStorage` kept in a JSON file, `{"<key>": bool | number, …}`, read with
/// UserDefaults' rules as `MemoryStorage` reads them: a missing key is `false`/`0`, the bool of
/// a number is `!= 0`, the number of a bool is 1 or 0, and `contains` is honest (only the values
/// set are stored). Changes stay in memory until [`FileStorage::save`], which replaces the file
/// whole ([`write_atomic`]). The shell picks the path; nothing here knows the OS's folders.
#[derive(Clone, Debug)]
pub struct FileStorage {
    path: PathBuf,
    values: BTreeMap<String, SettingValue>,
}

impl FileStorage {
    /// An empty storage that saves to `path` (nothing is read).
    pub fn new(path: impl Into<PathBuf>) -> FileStorage {
        FileStorage {
            path: path.into(),
            values: BTreeMap::new(),
        }
    }

    /// The storage in the file at `path`: empty if there is no file. A value that is neither a
    /// switch nor a number within ±1e9 (a hand edit) reads as not stored, so as its default. An
    /// error if the file can't be read or isn't a JSON object (`InvalidData`); the file is left
    /// alone, and the shell may start from [`FileStorage::new`].
    pub fn open(path: impl Into<PathBuf>) -> io::Result<FileStorage> {
        let path = path.into();
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(FileStorage::new(path)),
            Err(e) => return Err(e),
        };
        let object: Map<String, Value> = serde_json::from_str(&text)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        let values = object
            .into_iter()
            .filter_map(|(key, value)| {
                let value = match value {
                    Value::Bool(b) => SettingValue::Bool(b),
                    Value::Number(n) => SettingValue::Number(n.as_f64().and_then(bounded)?),
                    _ => return None,
                };
                Some((key, value))
            })
            .collect();
        Ok(FileStorage { path, values })
    }

    /// Writes every stored value to the file, replacing it whole (temp file, then rename).
    pub fn save(&self) -> io::Result<()> {
        let object: Map<String, Value> = self
            .values
            .iter()
            .map(|(key, value)| {
                let value = match *value {
                    SettingValue::Bool(b) => Value::Bool(b),
                    SettingValue::Number(n) => Value::from(n),
                };
                (key.clone(), value)
            })
            .collect();
        let text = serde_json::to_string_pretty(&Value::Object(object))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        write_atomic(&self.path, text.as_bytes())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl SettingsStorage for FileStorage {
    fn contains(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    fn bool(&self, key: &str) -> bool {
        match self.values.get(key) {
            Some(SettingValue::Bool(b)) => *b,
            Some(SettingValue::Number(n)) => *n != 0.0,
            None => false,
        }
    }

    fn number(&self, key: &str) -> f64 {
        match self.values.get(key) {
            Some(SettingValue::Bool(true)) => 1.0,
            Some(SettingValue::Bool(false)) => 0.0,
            Some(SettingValue::Number(n)) => *n,
            None => 0.0,
        }
    }

    fn set_bool(&mut self, key: &str, v: bool) {
        self.values.insert(key.to_string(), SettingValue::Bool(v));
    }

    fn set_number(&mut self, key: &str, v: f64) {
        self.values.insert(key.to_string(), SettingValue::Number(v));
    }

    fn remove(&mut self, key: &str) {
        self.values.remove(key);
    }
}

/// Replaces the file at `path` with `bytes` whole, as the Mac's `Data.write(.atomic)` does: they
/// go to `<name>.tmp` beside it, flushed to disk, which is then renamed over `path` (on Windows
/// too, where `rename` replaces). A reader sees the old file or the new one, never half of one.
/// The folder must exist.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let Some(name) = path.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the path names no file",
        ));
    };
    let mut temp_name = name.to_os_string();
    temp_name.push(".tmp");
    let temp = path.with_file_name(temp_name);
    let written = (|| {
        let mut file = fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}
