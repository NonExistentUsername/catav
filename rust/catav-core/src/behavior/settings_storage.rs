//! Where module settings are kept (new; replaces `UserDefaults` in `ModuleSettingsStore.swift`).
//! The Mac shell backs it with its UserDefaults; `MemoryStorage` keeps it in memory.

use std::collections::HashMap;

/// A key-value store with UserDefaults' reading rules: a missing key reads as `false` / `0`.
pub trait SettingsStorage {
    /// Whether a value is stored under `key` (UserDefaults' `object(forKey:) != nil`).
    fn contains(&self, key: &str) -> bool;
    fn bool(&self, key: &str) -> bool;
    fn number(&self, key: &str) -> f64;
    fn set_bool(&mut self, key: &str, v: bool);
    fn set_number(&mut self, key: &str, v: f64);
    fn remove(&mut self, key: &str);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stored {
    Bool(bool),
    Number(f64),
}

/// An in-memory `SettingsStorage` that coerces as UserDefaults does: the bool of a number is
/// `!= 0`, and the number of a bool is 1 or 0.
#[derive(Clone, Debug, Default)]
pub struct MemoryStorage {
    values: HashMap<String, Stored>,
}

impl MemoryStorage {
    pub fn new() -> MemoryStorage {
        MemoryStorage::default()
    }
}

impl SettingsStorage for MemoryStorage {
    fn contains(&self, key: &str) -> bool {
        self.values.contains_key(key)
    }

    fn bool(&self, key: &str) -> bool {
        match self.values.get(key) {
            Some(Stored::Bool(b)) => *b,
            Some(Stored::Number(n)) => *n != 0.0,
            None => false,
        }
    }

    fn number(&self, key: &str) -> f64 {
        match self.values.get(key) {
            Some(Stored::Bool(b)) => {
                if *b {
                    1.0
                } else {
                    0.0
                }
            }
            Some(Stored::Number(n)) => *n,
            None => 0.0,
        }
    }

    fn set_bool(&mut self, key: &str, v: bool) {
        self.values.insert(key.to_string(), Stored::Bool(v));
    }

    fn set_number(&mut self, key: &str, v: f64) {
        self.values.insert(key.to_string(), Stored::Number(v));
    }

    fn remove(&mut self, key: &str) {
        self.values.remove(key);
    }
}
