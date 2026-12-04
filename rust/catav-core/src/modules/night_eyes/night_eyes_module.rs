//! `Modules/NightEyes/NightEyesModule.swift`.

use super::night_fact::NightProjection;
use super::night_light::NightLight;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingKind, SettingSpec};
use crate::platform::Platform;

impl ModuleID {
    pub const NIGHT_EYES: ModuleID = ModuleID::new("nightEyes");
}

/// After sunset where the Mac is (or where the person said), the cat and its keyboard dim and only
/// its eyes and the lit keys glow.
#[derive(Clone, Copy, Debug)]
pub struct NightEyesModule;

impl NightEyesModule {
    /// 0: after sunset; 1: always.
    pub const WHEN: SettingKey<f64> = SettingKey::new(ModuleID::NIGHT_EYES, "when", 0.0);
    pub const LOCATED: SettingKey<bool> = SettingKey::new(ModuleID::NIGHT_EYES, "located", false);
    pub const LATITUDE: SettingKey<f64> = SettingKey::new(ModuleID::NIGHT_EYES, "latitude", 0.0);
    pub const LONGITUDE: SettingKey<f64> = SettingKey::new(ModuleID::NIGHT_EYES, "longitude", 0.0);
    /// How far the fur and keyboard dim at full night.
    pub const DIM: f64 = 0.55;
}

impl BehaviorModule for NightEyesModule {
    fn id(&self) -> ModuleID {
        ModuleID::NIGHT_EYES
    }

    fn title(&self) -> &'static str {
        "Night eyes"
    }

    fn summary(&self) -> &'static str {
        "After dark, only its eyes and the keys glow."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        self.settings_on(Platform::Mac)
    }

    fn settings_on(&self, platform: Platform) -> Vec<SettingSpec> {
        vec![
            SettingSpec::number(
                Self::WHEN,
                "When",
                SettingKind::Choice(vec![("After sunset", 0.0), ("Always", 1.0)]),
            ),
            SettingSpec::location(Self::LOCATED, Self::LATITUDE, Self::LONGITUDE, "Location")
                .with_footnote(platform.pick(
                    "Your location stays on this Mac. Without it, Catav estimates sunset from \
                     your time zone.",
                    "Your location stays on this computer. Without it, Catav estimates sunset \
                     from your time zone.",
                )),
        ]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::night_eyes_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(NightProjection);
        catalog.add_prop(NightLight);
    }
}
