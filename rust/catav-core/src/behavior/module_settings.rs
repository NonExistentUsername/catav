//! `Behavior/ModuleSettings.swift`.

use super::module::{BehaviorModule, ModuleID};
use crate::platform::Availability;
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// A stored option value.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SettingValue {
    Bool(bool),
    Number(f64),
}

/// A type an option can hold (`bool` or `f64`).
pub trait SettingType: Copy {
    fn from_value(value: SettingValue) -> Option<Self>;
    fn into_value(self) -> SettingValue;
}

impl SettingType for bool {
    fn from_value(value: SettingValue) -> Option<bool> {
        if let SettingValue::Bool(v) = value {
            Some(v)
        } else {
            None
        }
    }

    fn into_value(self) -> SettingValue {
        SettingValue::Bool(self)
    }
}

impl SettingType for f64 {
    fn from_value(value: SettingValue) -> Option<f64> {
        if let SettingValue::Number(v) = value {
            Some(v)
        } else {
            None
        }
    }

    fn into_value(self) -> SettingValue {
        SettingValue::Number(self)
    }
}

/// A typed option of a module, with its default. Read and written through `ModuleSettings`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct SettingKey<V> {
    pub module: ModuleID,
    pub name: &'static str,
    pub default_value: V,
}

impl<V> SettingKey<V> {
    pub const fn new(module: ModuleID, name: &'static str, default_value: V) -> SettingKey<V> {
        SettingKey {
            module,
            name,
            default_value,
        }
    }

    /// Where its value is stored: "module.name".
    pub fn storage_key(&self) -> String {
        format!("{}.{}", self.module, self.name)
    }
}

/// How Settings shows an option.
#[derive(Clone, PartialEq, Debug)]
pub enum SettingKind {
    Toggle,
    /// Labelled values; any other value is still accepted (and kept).
    Choice(Vec<(&'static str, f64)>),
    Slider(RangeInclusive<f64>),
    /// Minutes from midnight.
    TimeOfDay,
    /// A place the person may set (the spec's own key is whether one is set): latitude and longitude
    /// in degrees, rounded to 0.1°. Settings shows it with "Use My Location" and "Clear".
    Location {
        latitude: SettingKey<f64>,
        longitude: SettingKey<f64>,
    },
}

/// An option a module declares, for Settings to show.
#[derive(Clone, PartialEq, Debug)]
pub struct SettingSpec {
    /// The module the option belongs to.
    pub module: ModuleID,
    /// The key's name, unique within its module.
    pub name: &'static str,
    /// Where its value is stored: "module.name" (see `SettingKey::storage_key`).
    pub storage_key: String,
    pub title: &'static str,
    pub footnote: Option<&'static str>,
    pub kind: SettingKind,
    pub default_value: SettingValue,
    /// Shown only while this other option (a toggle of the same module) is on.
    pub shown_when: Option<&'static str>,
    /// Shown only while this other option (a choice of the same module) has this value.
    pub shown_when_equals: Option<(&'static str, f64)>,
}

impl SettingSpec {
    fn make(
        module: ModuleID,
        name: &'static str,
        storage_key: String,
        title: &'static str,
        kind: SettingKind,
        default_value: SettingValue,
    ) -> SettingSpec {
        SettingSpec {
            module,
            name,
            storage_key,
            title,
            footnote: None,
            kind,
            default_value,
            shown_when: None,
            shown_when_equals: None,
        }
    }

    /// A toggle.
    pub fn toggle(key: SettingKey<bool>, title: &'static str) -> SettingSpec {
        SettingSpec::make(
            key.module,
            key.name,
            key.storage_key(),
            title,
            SettingKind::Toggle,
            SettingValue::Bool(key.default_value),
        )
    }

    /// A choice, slider or time of day.
    pub fn number(key: SettingKey<f64>, title: &'static str, kind: SettingKind) -> SettingSpec {
        SettingSpec::make(
            key.module,
            key.name,
            key.storage_key(),
            title,
            kind,
            SettingValue::Number(key.default_value),
        )
    }

    /// A place the person may set: `located` says whether one is, `latitude` and `longitude` hold it.
    pub fn location(
        located: SettingKey<bool>,
        latitude: SettingKey<f64>,
        longitude: SettingKey<f64>,
        title: &'static str,
    ) -> SettingSpec {
        SettingSpec::make(
            located.module,
            located.name,
            located.storage_key(),
            title,
            SettingKind::Location {
                latitude,
                longitude,
            },
            SettingValue::Bool(located.default_value),
        )
    }

    /// With a footnote under it.
    pub fn with_footnote(mut self, footnote: &'static str) -> SettingSpec {
        self.footnote = Some(footnote);
        self
    }

    /// Shown only while `toggle` is on.
    pub fn with_shown_when(mut self, toggle: SettingKey<bool>) -> SettingSpec {
        self.shown_when = Some(toggle.name);
        self
    }

    /// Shown only while `choice` has `value` (a Custom level, say).
    pub fn with_shown_when_equals(mut self, choice: SettingKey<f64>, value: f64) -> SettingSpec {
        self.shown_when_equals = Some((choice.name, value));
        self
    }
}

/// The module switches and option values the person chose. Anything not set is at its default, so
/// an empty one is the cat as it ships. Any value is kept, not just a declared choice.
///
/// With them, which features this computer can serve (phase 4): one it can't reads as off,
/// however it is switched, and the switch is kept for a computer that can.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ModuleSettings {
    /// Switches by module name, options by `SettingKey::storage_key` ("module.name"). One map
    /// keeps the brain's facts (which carry the config) cheap to hand to every condition and rule.
    values: BTreeMap<String, SettingValue>,
    /// Not a setting: never in `entries`, so never stored.
    availability: Availability,
}

impl ModuleSettings {
    pub fn new() -> ModuleSettings {
        ModuleSettings::default()
    }

    /// Swift's `isOn(_:default:)`; off, whatever the switch, for a feature this computer can't
    /// serve.
    pub fn is_on_id(&self, id: ModuleID, default: bool) -> bool {
        if !self.availability.is_available(id) {
            return false;
        }
        match self.values.get(id.name()) {
            Some(SettingValue::Bool(v)) => *v,
            _ => default,
        }
    }

    /// Whether `module` is on: its switch, else its default.
    pub fn is_on(&self, module: &dyn BehaviorModule) -> bool {
        self.is_on_id(module.id(), module.enabled_by_default())
    }

    /// Which features this computer can serve (everything, unless a shell says otherwise).
    pub fn availability(&self) -> &Availability {
        &self.availability
    }

    pub fn set_availability(&mut self, availability: Availability) {
        self.availability = availability;
    }

    /// Swift's `set(_:on:)`.
    pub fn set_on(&mut self, id: ModuleID, on: bool) {
        self.values
            .insert(id.name().to_string(), SettingValue::Bool(on));
    }

    /// An option's value, else its default (Swift's `self[key]`).
    pub fn get<V: SettingType>(&self, key: SettingKey<V>) -> V {
        self.stored(key.module, key.name)
            .and_then(|v| V::from_value(*v))
            .unwrap_or(key.default_value)
    }

    /// The value stored under "module.name" (`SettingKey::storage_key`). The brain reads options
    /// every frame, so the key is spelled on the stack rather than in a new `String`.
    fn stored(&self, module: ModuleID, name: &str) -> Option<&SettingValue> {
        let module = module.name();
        let len = module.len() + 1 + name.len();
        let mut buf = [0u8; 128];
        if len > buf.len() {
            return self.values.get(&format!("{module}.{name}"));
        }
        buf[..module.len()].copy_from_slice(module.as_bytes());
        buf[module.len()] = b'.';
        buf[module.len() + 1..len].copy_from_slice(name.as_bytes());
        // Two strings joined by '.' are UTF-8.
        let key = std::str::from_utf8(&buf[..len]).ok()?;
        self.values.get(key)
    }

    /// Sets an option (Swift's `self[key] = value`).
    pub fn set<V: SettingType>(&mut self, key: SettingKey<V>, value: V) {
        self.values.insert(key.storage_key(), value.into_value());
    }

    /// A declared option's value, untyped (for Settings, which shows options it doesn't know).
    pub fn get_spec(&self, spec: &SettingSpec) -> SettingValue {
        self.values
            .get(&spec.storage_key)
            .copied()
            .unwrap_or(spec.default_value)
    }

    pub fn set_spec(&mut self, spec: &SettingSpec, value: SettingValue) {
        self.values.insert(spec.storage_key.clone(), value);
    }

    /// Whether Settings shows `spec`, one of `specs` (its module's options): its toggle is on and its
    /// choice has the value it waits for, if it depends on them.
    pub fn shows(&self, spec: &SettingSpec, specs: &[SettingSpec]) -> bool {
        if let Some(name) = spec.shown_when
            && let Some(toggle) = specs.iter().find(|s| s.name == name)
            && self.get_spec(toggle) != SettingValue::Bool(true)
        {
            return false;
        }
        if let Some((name, value)) = spec.shown_when_equals
            && let Some(choice) = specs.iter().find(|s| s.name == name)
        {
            let SettingValue::Number(v) = self.get_spec(choice) else {
                return false;
            };
            if v != value {
                return false;
            }
        }
        true
    }

    /// Forgets a place (a `Location` spec): no longer set, and its coordinates zeroed (they're stored).
    pub fn clear_location(&mut self, spec: &SettingSpec) {
        let SettingKind::Location {
            latitude,
            longitude,
        } = spec.kind
        else {
            return;
        };
        self.set_spec(spec, SettingValue::Bool(false));
        self.set(latitude, 0.0);
        self.set(longitude, 0.0);
    }

    /// The explicitly set values: switches keyed by module name, options by `storage_key`.
    pub fn entries(&self) -> Vec<(String, SettingValue)> {
        self.values.iter().map(|(k, v)| (k.clone(), *v)).collect()
    }
}
