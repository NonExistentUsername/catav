use super::behavior_catalog::BehaviorCatalog;
use super::catalog_builder::CatalogBuilder;
use super::core_module::CoreModule;
use super::module::{BehaviorModule, ModuleID};
use super::senses::keyboard_projection::KeyboardProjection;
use super::senses::pointer_projection::PointerProjection;
use super::senses::projection::Projection;
use super::senses::requests_projection::RequestsProjection;
use super::senses::system_projection::SystemProjection;
use crate::modules::battery::battery_module::BatteryModule;
use crate::modules::break_reminders::break_reminders_module::BreakRemindersModule;
use crate::modules::christmas::christmas_module::ChristmasModule;
use crate::modules::dozing::dozing_module::DozingModule;
use crate::modules::headphones::headphones_module::HeadphonesModule;
use crate::modules::idle_life::idle_life_module::IdleLifeModule;
use crate::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use crate::modules::music::music_module::MusicModule;
use crate::modules::new_year::new_year_module::NewYearModule;
use crate::modules::night_eyes::night_eyes_module::NightEyesModule;
use crate::modules::petting::petting_module::PettingModule;
use crate::modules::popcorn::popcorn_module::PopcornModule;
use crate::modules::reactions::reactions_module::ReactionsModule;
use crate::modules::routines::routines_module::RoutinesModule;
use crate::modules::sleep::sleep_module::SleepModule;
use crate::modules::welcome_back::welcome_back_module::WelcomeBackModule;
use crate::platform::{Availability, Platform};
use std::sync::{Arc, LazyLock};

static STANDARD: LazyLock<Arc<BehaviorCatalog>> =
    LazyLock::new(|| Arc::new(CatalogBuilder::build(BehaviorCatalog::standard_modules())));

impl BehaviorCatalog {
    /// The cat as it ships: the core cat plus its feature modules (`modules/`).
    pub fn standard() -> Arc<BehaviorCatalog> {
        STANDARD.clone()
    }

    /// The cat as it ships on `platform`, which can serve `availability` (Windows and
    /// Linux). The Mac with everything is `standard()`; any other is built anew, once per shell.
    pub fn standard_on(platform: Platform, availability: Availability) -> Arc<BehaviorCatalog> {
        if platform == Platform::Mac && availability == Availability::all() {
            return Self::standard();
        }
        Arc::new(CatalogBuilder::build_on(
            Self::standard_modules(),
            platform,
            availability,
        ))
    }

    /// The modules the cat ships with, core first, in an order the golden traces pin: activities
    /// are picked,
    /// layers placed and props reported in this order (`tests/standard_catalog.rs` pins it).
    pub fn standard_modules() -> Vec<Arc<dyn BehaviorModule>> {
        vec![
            Arc::new(CoreModule),
            Arc::new(SleepModule),
            Arc::new(IdleLifeModule),
            Arc::new(PettingModule),
            Arc::new(ReactionsModule),
            Arc::new(BreakRemindersModule),
            Arc::new(PopcornModule),
            Arc::new(HeadphonesModule),
            Arc::new(ChristmasModule),
            Arc::new(NewYearModule),
            Arc::new(DozingModule),
            Arc::new(KeyboardBacklightModule),
            Arc::new(RoutinesModule),
            Arc::new(WelcomeBackModule),
            Arc::new(NightEyesModule),
            Arc::new(BatteryModule),
            Arc::new(MusicModule),
        ]
    }

    /// The switchable features in the order Settings › Behavior shows them: the absent cat (sleep,
    /// routines), the cat with you, the scene, then the seasons. The catalog's own order (which sets
    /// how parts run) stays as it is.
    pub fn settings_order(&self) -> Vec<Arc<dyn BehaviorModule>> {
        let order = Self::SETTINGS_RANKING;
        let rank = |m: &Arc<dyn BehaviorModule>| {
            order
                .iter()
                .position(|id| *id == m.id())
                .unwrap_or(order.len())
        };
        let mut features: Vec<Arc<dyn BehaviorModule>> = self
            .modules()
            .iter()
            .filter(|m| m.switchable())
            .cloned()
            .collect();
        // Ordered by rank, then by module offset; a stable sort by rank gives that order, and the
        // golden traces pin it.
        features.sort_by_key(rank);
        features
    }

    /// Settings › Behavior's order. Every switchable feature needs a place here
    /// (`settings_order_problems`); one without would go last.
    pub const SETTINGS_RANKING: [ModuleID; 16] = [
        ModuleID::SLEEP,
        ModuleID::ROUTINES,
        ModuleID::WELCOME_BACK,
        ModuleID::IDLE_LIFE,
        ModuleID::PETTING,
        ModuleID::REACTIONS,
        ModuleID::DOZING,
        ModuleID::BREAK_REMINDERS,
        ModuleID::POPCORN,
        ModuleID::HEADPHONES,
        ModuleID::MUSIC,
        ModuleID::BATTERY,
        ModuleID::KEYBOARD_BACKLIGHT,
        ModuleID::NIGHT_EYES,
        ModuleID::CHRISTMAS,
        ModuleID::NEW_YEAR,
    ];

    /// Switchable features of `modules` with no place in `SETTINGS_RANKING`.
    pub fn settings_order_problems(modules: &[Arc<dyn BehaviorModule>]) -> Vec<String> {
        modules
            .iter()
            .filter(|m| m.switchable() && !Self::SETTINGS_RANKING.contains(&m.id()))
            .map(|m| {
                format!(
                    "{} has no place in Settings › Behavior (BehaviorCatalog.settingsRanking)",
                    m.id()
                )
            })
            .collect()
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
