//! The cold-path JSON the core takes and gives (the contract's "JSON shapes"): a live cat's
//! setup, `Config`, `Settings`, `Theme` and key labels. Every module, option and key is checked
//! against the catalog (`catav_shell::settings::settings_from_map`): a name it doesn't know, a
//! value of the wrong type or a number that isn't one refuses the whole value (`None`), so a
//! refused call changes nothing.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module_settings::{ModuleSettings, SettingValue};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_draw::theme::CatTheme;
use catav_shell::bounds::{bounded, width_ok};
use catav_shell::settings::settings_from_map;
use serde::Deserialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// A live cat's setup: `{"layout","theme","config","widthPt"}`, every key needed.
pub(crate) struct Setup {
    pub layout: PhysicalLayout,
    pub theme: CatTheme,
    pub config: BrainConfig,
    /// The view's width in points: positive.
    pub width: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetupJson {
    layout: LayoutJson,
    theme: CatTheme,
    config: ConfigJson,
    width_pt: f64,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum LayoutJson {
    Ansi,
    Iso,
    Jis,
}

/// `Config`: `{"settings":Settings,"mirroringPaused":bool,"sleepDelay":number}`. `sleepDelay`
/// is Sleep's "Fall asleep after" (`BrainConfig.sleepDelay`); left out, the settings' value
/// stands.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ConfigJson {
    settings: SettingsJson,
    mirroring_paused: bool,
    #[serde(default)]
    sleep_delay: Option<f64>,
}

/// `Settings`: the explicitly set values (`ModuleSettings::entries`), switches by module id,
/// options by storage key.
type SettingsJson = BTreeMap<String, SettingJson>;

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
pub(crate) enum SettingJson {
    Bool(bool),
    Number(f64),
}

pub(crate) fn setup(json: &str, catalog: &BehaviorCatalog) -> Option<Setup> {
    let s: SetupJson = serde_json::from_str(json).ok()?;
    if !width_ok(s.width_pt) {
        return None;
    }
    Some(Setup {
        layout: match s.layout {
            LayoutJson::Ansi => PhysicalLayout::Ansi,
            LayoutJson::Iso => PhysicalLayout::Iso,
            LayoutJson::Jis => PhysicalLayout::Jis,
        },
        theme: s.theme,
        config: brain_config(s.config, catalog)?,
        width: s.width_pt,
    })
}

pub(crate) fn config(json: &str, catalog: &BehaviorCatalog) -> Option<BrainConfig> {
    brain_config(serde_json::from_str(json).ok()?, catalog)
}

fn brain_config(c: ConfigJson, catalog: &BehaviorCatalog) -> Option<BrainConfig> {
    let mut config = BrainConfig {
        modules: module_settings(&c.settings, catalog)?,
        mirroring_paused: c.mirroring_paused,
        ..BrainConfig::new()
    };
    if let Some(delay) = c.sleep_delay {
        config.set_sleep_delay(number(SettingJson::Number(delay))?);
    }
    Some(config)
}

/// `Settings` (every function taking it parses it here).
pub(crate) fn settings(json: &str, catalog: &BehaviorCatalog) -> Option<ModuleSettings> {
    module_settings(&serde_json::from_str(json).ok()?, catalog)
}

/// `settings` as `Settings`: its explicitly set values (`ModuleSettings::entries`).
pub(crate) fn settings_value(settings: &ModuleSettings) -> Value {
    let entries: Map<String, Value> = settings
        .entries()
        .into_iter()
        .map(|(key, v)| (key, setting_value(v)))
        .collect();
    Value::Object(entries)
}

/// A setting as JSON: `true`/`false` or a number.
pub(crate) fn setting_value(value: SettingValue) -> Value {
    match value {
        SettingValue::Bool(b) => Value::Bool(b),
        SettingValue::Number(n) => Value::from(n),
    }
}

/// `Settings` as `ModuleSettings`: a switch for each switchable module named, an option for
/// each storage key a module declares (a place's coordinates included), each of its type.
fn module_settings(entries: &SettingsJson, catalog: &BehaviorCatalog) -> Option<ModuleSettings> {
    let map = entries.iter().map(|(key, &value)| {
        let value = match value {
            SettingJson::Bool(b) => SettingValue::Bool(b),
            SettingJson::Number(n) => SettingValue::Number(n),
        };
        (key.as_str(), value)
    });
    settings_from_map(map, catalog).ok()
}

/// A setting's number: finite, within ±1e9 (`catav_shell::bounds::MAX_NUMBER`).
pub(crate) fn number(value: SettingJson) -> Option<f64> {
    match value {
        SettingJson::Number(n) => bounded(n),
        SettingJson::Bool(_) => None,
    }
}

/// `Theme`: Swift's `CatTheme` `Codable` form (`catav_draw::theme`).
pub(crate) fn theme(json: &str) -> Option<CatTheme> {
    serde_json::from_str(json).ok()
}

/// Key labels: `{"<key code>":"label"}`, each code a `u16` in decimal.
pub(crate) fn labels(json: &str) -> Option<BTreeMap<KeyCode, String>> {
    let map: BTreeMap<String, String> = serde_json::from_str(json).ok()?;
    map.into_iter()
        .map(|(code, label)| Some((KeyCode(code.parse().ok()?), label)))
        .collect()
}
