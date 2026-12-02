//! `Behavior/CoreModule.swift`.

use super::activity::Activity;
use super::behavior_catalog::BehaviorCatalog;
use super::caps_lock_light::CapsLockLight;
use super::catalog_builder::CatalogBuilder;
use super::modes::mode_tree::ModeSpec;
use super::module::{BehaviorModule, ModuleID};
use super::reactions::landing_rule::LandingRule;
use super::senses::calendar_fact::CalendarProjection;
use crate::animation::animation_layer::LayerSpec;

/// The cat itself: its senses, its mode tree, its spontaneous activities and gestures, and its
/// animation layers. Always on.
///
/// ```text
/// cat
/// ├─ dragged
/// ├─ asleep            (Sleep)
/// └─ awake
///    ├─ attending      coveringEyes · petting (Petting) · breakNudge (Break reminders)
///    ├─ typing
///    └─ resting        idle · drowsy (Sleep)
/// ```
#[derive(Clone, Copy, Debug)]
pub struct CoreModule;

impl BehaviorModule for CoreModule {
    fn id(&self) -> ModuleID {
        ModuleID::CORE
    }

    fn title(&self) -> &'static str {
        "Core"
    }

    fn summary(&self) -> &'static str {
        "The cat itself; always on."
    }

    fn switchable(&self) -> bool {
        false
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        for spec in [
            ModeSpec::cat(),
            ModeSpec::awake(),
            ModeSpec::attending(),
            ModeSpec::resting(),
            ModeSpec::dragged(),
            ModeSpec::typing(),
            ModeSpec::idle(),
            ModeSpec::covering_eyes(),
        ] {
            catalog.add_mode(spec);
        }
        catalog.add_activity(Activity::wave());
        for layer in LayerSpec::standard() {
            catalog.add_layer(layer);
        }
        for projection in BehaviorCatalog::standard_projections() {
            catalog.add_boxed_projection(projection);
        }
        catalog.add_projection(CalendarProjection);
        catalog.add_reaction(LandingRule);
        catalog.add_prop(CapsLockLight);
    }
}
