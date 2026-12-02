//! `Modules/Routines/RoutinesModule.swift`.

use super::routine_props::{FoodBowl, LitterPuffs, PaperClip};
use super::routines_fact::RoutinesProjection;
use crate::behavior::activity::Activity;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::mode_tree::ModeSpec;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingKind, SettingSpec};

impl ModuleID {
    pub const ROUTINES: ModuleID = ModuleID::new("routines");
}

/// While the person is away the cat lives its day: it eats from a bowl, washes thoroughly, visits
/// the litter box and naps, waking now and then between naps for a routine.
#[derive(Clone, Copy, Debug)]
pub struct RoutinesModule;

impl RoutinesModule {
    /// 0 Rarely, 1 Sometimes, 2 Often.
    pub const OFTEN: SettingKey<f64> = SettingKey::new(ModuleID::ROUTINES, "often", 1.0);
    pub const EATS: SettingKey<bool> = SettingKey::new(ModuleID::ROUTINES, "eats", true);
    pub const WASHES: SettingKey<bool> = SettingKey::new(ModuleID::ROUTINES, "washes", true);
    pub const LITTER: SettingKey<bool> = SettingKey::new(ModuleID::ROUTINES, "litter", true);
    pub const PAPER_CLIP: SettingKey<bool> = SettingKey::new(ModuleID::ROUTINES, "paperClip", true);
}

impl BehaviorModule for RoutinesModule {
    fn id(&self) -> ModuleID {
        ModuleID::ROUTINES
    }

    fn title(&self) -> &'static str {
        "Routines while you're away"
    }

    fn summary(&self) -> &'static str {
        "Eats, washes and visits the litter box between naps."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![
            SettingSpec::number(
                Self::OFTEN,
                "How often",
                SettingKind::Choice(vec![("Rarely", 0.0), ("Sometimes", 1.0), ("Often", 2.0)]),
            ),
            SettingSpec::toggle(Self::EATS, "Eats"),
            SettingSpec::toggle(Self::WASHES, "Washes"),
            SettingSpec::toggle(Self::LITTER, "Visits the litter box"),
            SettingSpec::toggle(Self::PAPER_CLIP, "Plays with a paper clip"),
        ]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::routines_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(RoutinesProjection::new());
        catalog.add_mode(ModeSpec::routine());
        catalog.add_activity(Activity::eat_meal());
        catalog.add_activity(Activity::wash());
        catalog.add_activity(Activity::litter_trip());
        catalog.add_activity(Activity::bat_paper_clip());
        catalog.add_prop(FoodBowl);
        catalog.add_prop(LitterPuffs);
        catalog.add_prop(PaperClip);
    }
}
