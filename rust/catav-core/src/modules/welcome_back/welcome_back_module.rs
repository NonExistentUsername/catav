//! `Modules/WelcomeBack/WelcomeBackModule.swift`.

use super::welcome_back_fact::{WelcomeBackProjection, WelcomeBackRule};
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingKind, SettingSpec};

impl ModuleID {
    pub const WELCOME_BACK: ModuleID = ModuleID::new("welcomeBack");
}

/// A greeting when the person comes back after hours away (a key, the pointer, a stroke). A cat
/// that slept through the absence greets instead of startling.
#[derive(Clone, Copy, Debug)]
pub struct WelcomeBackModule;

impl WelcomeBackModule {
    pub const AFTER: SettingKey<f64> = SettingKey::new(ModuleID::WELCOME_BACK, "after", 7200.0);
}

impl BehaviorModule for WelcomeBackModule {
    fn id(&self) -> ModuleID {
        ModuleID::WELCOME_BACK
    }

    fn title(&self) -> &'static str {
        "Welcome back"
    }

    fn summary(&self) -> &'static str {
        "Greets you when you’re back after hours away."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![SettingSpec::number(
            Self::AFTER,
            "Away for",
            SettingKind::Choice(vec![
                ("1 hour", 3600.0),
                ("2 hours", 7200.0),
                ("4 hours", 14400.0),
            ]),
        )]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::welcome_back_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(WelcomeBackProjection);
        catalog.add_reaction(WelcomeBackRule);
    }
}
