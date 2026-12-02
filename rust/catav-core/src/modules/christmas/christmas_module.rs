//! `Modules/Christmas/ChristmasModule.swift`.

use super::christmas_fact::ChristmasProjection;
use super::falling_snow::FallingSnow;
use super::santa_hat::SantaHat;
use super::settled_snow::SettledSnow;
use super::snow_shake_layer::SnowShakeLayer;
use crate::animation::animation_layer::LayerSpec;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingKind, SettingSpec};
use crate::behavior::senses::calendar_fact::CalendarDay;

impl ModuleID {
    pub const CHRISTMAS: ModuleID = ModuleID::new("christmas");
}

/// Christmas: a Santa hat and gentle snow, around Christmas or as the person chooses.
#[derive(Clone, Copy, Debug)]
pub struct ChristmasModule;

impl ChristmasModule {
    /// 0 Around Christmas (Dec 20–26), 1 Holiday season (Dec 1 – Jan 15), 2 Always.
    pub const WHEN: SettingKey<f64> = SettingKey::new(ModuleID::CHRISTMAS, "when", 0.0);
    pub const HAT: SettingKey<bool> = SettingKey::new(ModuleID::CHRISTMAS, "hat", true);
    pub const SNOW: SettingKey<bool> = SettingKey::new(ModuleID::CHRISTMAS, "snow", true);

    /// Whether it's Christmas by the person's choice: always, the holiday season, or Dec 20–26.
    pub fn is_active(facts: &BrainFacts) -> bool {
        let day = facts.fact::<CalendarDay>();
        let when = facts.config.modules.get(Self::WHEN);
        if when == 2.0 {
            true
        } else if when == 1.0 {
            day.within((12, 1), (1, 15))
        } else {
            day.within((12, 20), (12, 26))
        }
    }
}

impl BehaviorModule for ChristmasModule {
    fn id(&self) -> ModuleID {
        ModuleID::CHRISTMAS
    }

    fn title(&self) -> &'static str {
        "Christmas"
    }

    fn summary(&self) -> &'static str {
        "A Santa hat and gentle snow around Christmas."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![
            SettingSpec::number(
                Self::WHEN,
                "When",
                SettingKind::Choice(vec![
                    ("Around Christmas (Dec 20–26)", 0.0),
                    ("Holiday season (Dec 1 – Jan 15)", 1.0),
                    ("Always", 2.0),
                ]),
            ),
            SettingSpec::toggle(Self::HAT, "Santa hat"),
            SettingSpec::toggle(Self::SNOW, "Snow"),
        ]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::christmas_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(ChristmasProjection);
        catalog.add_prop(SantaHat);
        catalog.add_prop(FallingSnow);
        catalog.add_prop(SettledSnow);
        catalog.add_layer_after(
            LayerSpec::new("snowShake", |_, _| Box::new(SnowShakeLayer::default())),
            "props",
        );
    }
}
