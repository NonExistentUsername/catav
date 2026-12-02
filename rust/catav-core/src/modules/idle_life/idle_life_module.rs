//! `Modules/IdleLife/IdleLifeModule.swift`.

use crate::behavior::activity::Activity;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::module::{BehaviorModule, ModuleID};

impl ModuleID {
    pub const IDLE_LIFE: ModuleID = ModuleID::new("idleLife");
}

/// The spontaneous activities of a resting cat, registered in the order the random picker draws
/// them.
#[derive(Clone, Copy, Debug)]
pub struct IdleLifeModule;

impl BehaviorModule for IdleLifeModule {
    fn id(&self) -> ModuleID {
        ModuleID::IDLE_LIFE
    }

    fn title(&self) -> &'static str {
        "Idle life"
    }

    fn summary(&self) -> &'static str {
        "Grooms, stretches, yawns, and watches your pointer."
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::idle_life_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        for activity in [
            Activity::look_around(),
            Activity::ear_twitch(),
            Activity::groom(),
            Activity::stretch(),
            Activity::yawn(),
            Activity::tail_curl(),
            Activity::sit_shift(),
            Activity::slow_blink(),
        ] {
            catalog.add_activity(activity);
        }
    }
}
