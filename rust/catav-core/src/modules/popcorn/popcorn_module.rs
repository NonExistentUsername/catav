//! `Modules/Popcorn/PopcornModule.swift`.

use super::popcorn_bucket::PopcornBucket;
use super::popcorn_fact::PopcornProjection;
use super::snack_motion_layer::SnackMotionLayer;
use super::tea_mug::TeaMug;
use crate::behavior::activity::Activity;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::mode_tree::ModeSpec;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingKind, SettingSpec};

impl ModuleID {
    pub const POPCORN: ModuleID = ModuleID::new("popcorn");
}

/// Popcorn while the person watches a video: the viewing session, the watching mood, snacking and
/// refills, and the bucket beside the keyboard. Everything popcorn lives in this folder; this is
/// the one place it plugs into a catalog.
#[derive(Clone, Copy, Debug)]
pub struct PopcornModule;

impl PopcornModule {
    /// What to snack on: 0 Auto (tea in winter), 1 Popcorn, 2 Tea.
    pub const SNACK: SettingKey<f64> = SettingKey::new(ModuleID::POPCORN, "snack", 0.0);
}

impl BehaviorModule for PopcornModule {
    fn id(&self) -> ModuleID {
        ModuleID::POPCORN
    }

    fn title(&self) -> &'static str {
        "Popcorn while watching videos"
    }

    fn summary(&self) -> &'static str {
        "Snacks beside the keyboard while a video plays — tea in winter."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![SettingSpec::number(
            Self::SNACK,
            "Snack",
            SettingKind::Choice(vec![
                ("Auto (tea in winter)", 0.0),
                ("Popcorn", 1.0),
                ("Tea", 2.0),
            ]),
        )]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::popcorn_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_mode(ModeSpec::watching_video());
        catalog.add_activity(Activity::eat_popcorn());
        catalog.add_activity(Activity::refill_popcorn());
        catalog.add_activity(Activity::sip_tea());
        catalog.add_activity(Activity::refill_tea());
        catalog.add_projection(PopcornProjection::new());
        catalog.add_prop(PopcornBucket);
        catalog.add_prop(TeaMug);
        catalog.add_layer_after(SnackMotionLayer::popcorn(), "props");
        catalog.add_layer_after(SnackMotionLayer::tea(), "popcornMotion");
    }
}
