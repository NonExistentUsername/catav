//! `Modules/Petting/PettingModule.swift`.

use crate::animation::clips::ClipSpec;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::mode_tree::ModeSpec;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingKind, SettingSpec};

impl ModuleID {
    pub const PETTING: ModuleID = ModuleID::new("petting");
}

/// Being stroked: purring and kneading.
#[derive(Clone, Copy, Debug)]
pub struct PettingModule;

impl PettingModule {
    pub const PURR: SettingKey<bool> = SettingKey::new(ModuleID::PETTING, "purr", false);
    pub const PURR_VOLUME: SettingKey<f64> = SettingKey::new(ModuleID::PETTING, "purrVolume", 0.5);
}

impl BehaviorModule for PettingModule {
    fn id(&self) -> ModuleID {
        ModuleID::PETTING
    }

    fn title(&self) -> &'static str {
        "Petting"
    }

    fn summary(&self) -> &'static str {
        "Stroke the cat by moving the pointer back and forth over its head."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![
            SettingSpec::toggle(Self::PURR, "Purr when petted"),
            SettingSpec::number(Self::PURR_VOLUME, "Volume", SettingKind::Slider(0.05..=1.0))
                .with_shown_when(Self::PURR),
        ]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::petting_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_mode(ModeSpec::petting());
        catalog.add_clip(ClipSpec::knead());
    }
}
