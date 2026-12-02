//! `Modules/Dozing/DozingModule.swift`.

use super::doze_bob_layer::DozeBobLayer;
use super::doze_fact::DozeProjection;
use crate::animation::animation_layer::LayerSpec;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::mode_tree::ModeSpec;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingKind, SettingSpec};

impl ModuleID {
    pub const DOZING: ModuleID = ModuleID::new("dozing");
}

/// After a long stretch of typing the cat nods off at the keys while its paws keep typing; it
/// jerks awake now and then, and is caught napping when you stop.
#[derive(Clone, Copy, Debug)]
pub struct DozingModule;

impl DozingModule {
    /// Seconds of typing (pauses under 2 minutes don't break it) before it nods off; half at
    /// bedtime.
    pub const AFTER: SettingKey<f64> = SettingKey::new(ModuleID::DOZING, "after", 2700.0);
}

impl BehaviorModule for DozingModule {
    fn id(&self) -> ModuleID {
        ModuleID::DOZING
    }

    fn title(&self) -> &'static str {
        "Dozing off while typing"
    }

    fn summary(&self) -> &'static str {
        "After a long stretch of typing, the cat nods off at the keys — its paws keep typing."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![SettingSpec::number(
            Self::AFTER,
            "Nods off after",
            SettingKind::Choice(vec![
                ("20 minutes of typing", 1200.0),
                ("45 minutes of typing", 2700.0),
                ("90 minutes of typing", 5400.0),
            ]),
        )]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::dozing_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(DozeProjection);
        catalog.add_mode(ModeSpec::dozing_at_keys());
        catalog.add_layer_after(
            LayerSpec::new("dozeBob", |_, _| Box::new(DozeBobLayer::default())),
            "modePose",
        );
    }
}
