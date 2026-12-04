//! `Behavior/Module.swift`.

use super::behavior_preview::BehaviorPreview;
use super::catalog_builder::CatalogBuilder;
use super::module_settings::SettingSpec;
use crate::platform::Platform;
use std::fmt;

/// Names a behavior module (stable: it also prefixes the module's stored settings).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct ModuleID(&'static str);

impl ModuleID {
    pub const fn new(name: &'static str) -> ModuleID {
        ModuleID(name)
    }

    pub fn name(&self) -> &'static str {
        self.0
    }

    /// The cat itself; always on.
    pub const CORE: ModuleID = ModuleID("core");
}

impl fmt::Display for ModuleID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// One feature of the cat: its modes, activities, gestures, senses, props and layers. A module
/// registers its parts into a `CatalogBuilder`, in any order; the builder checks them all once.
pub trait BehaviorModule: Send + Sync {
    fn id(&self) -> ModuleID;
    fn title(&self) -> &'static str;
    /// One line for Settings.
    fn summary(&self) -> &'static str;
    /// Whether the person can turn it off (false only for core).
    fn switchable(&self) -> bool {
        true
    }
    fn enabled_by_default(&self) -> bool {
        true
    }
    /// Its options, in the order Settings shows them; their values reach the cat in `BrainConfig::modules`.
    fn settings(&self) -> Vec<SettingSpec> {
        vec![]
    }
    /// Scenes Settings can play to show the feature (a ▶ beside it), in the order shown.
    fn previews(&self) -> Vec<BehaviorPreview> {
        vec![]
    }
    /// `settings()` as Settings shows them on `platform`: the same options (keys, kinds,
    /// defaults), worded for that computer ("this Mac" or "this computer"). A module whose words
    /// name the computer overrides both, `settings()` being its Mac wording.
    fn settings_on(&self, platform: Platform) -> Vec<SettingSpec> {
        let _ = platform;
        self.settings()
    }
    /// `previews()` as they play on `platform`: the same scenes, worded and keyed for that
    /// computer (⌘C or Ctrl+C). A module whose scenes name the computer or its keys overrides
    /// both, `previews()` being its Mac scenes.
    fn previews_on(&self, platform: Platform) -> Vec<BehaviorPreview> {
        let _ = platform;
        self.previews()
    }
    fn register(&self, catalog: &mut CatalogBuilder);
}
