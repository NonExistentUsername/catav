//! `Behavior/StandardCatalog.swift` (Settings' order, `settingsOrder`, arrives in Task 11).

use super::behavior_catalog::BehaviorCatalog;
use super::catalog_builder::CatalogBuilder;
use super::core_module::CoreModule;
use super::module::BehaviorModule;
use super::senses::keyboard_projection::KeyboardProjection;
use super::senses::pointer_projection::PointerProjection;
use super::senses::projection::Projection;
use super::senses::requests_projection::RequestsProjection;
use super::senses::system_projection::SystemProjection;
use crate::modules::break_reminders::break_reminders_module::BreakRemindersModule;
use crate::modules::idle_life::idle_life_module::IdleLifeModule;
use crate::modules::petting::petting_module::PettingModule;
use crate::modules::reactions::reactions_module::ReactionsModule;
use crate::modules::sleep::sleep_module::SleepModule;
use std::sync::{Arc, LazyLock};

static STANDARD: LazyLock<Arc<BehaviorCatalog>> =
    LazyLock::new(|| Arc::new(CatalogBuilder::build(BehaviorCatalog::standard_modules())));

impl BehaviorCatalog {
    /// The cat as it ships: the core cat plus its feature modules (`modules/`).
    pub fn standard() -> Arc<BehaviorCatalog> {
        STANDARD.clone()
    }

    /// The modules the cat ships with, core first. Tasks 9–10 add the rest of the feature
    /// modules, each at its place in Swift's list.
    pub fn standard_modules() -> Vec<Arc<dyn BehaviorModule>> {
        vec![
            Arc::new(CoreModule),
            Arc::new(SleepModule),
            Arc::new(IdleLifeModule),
            Arc::new(PettingModule),
            Arc::new(ReactionsModule),
            Arc::new(BreakRemindersModule),
        ]
    }

    /// The core senses: keyboard, pointer, system (idle times, Secure Input, bedtime) and requests
    /// (nap, drag, a requested activity).
    pub fn standard_projections() -> Vec<Box<dyn Projection>> {
        vec![
            Box::new(KeyboardProjection),
            Box::new(PointerProjection::new()),
            Box::new(SystemProjection),
            Box::new(RequestsProjection),
        ]
    }
}
