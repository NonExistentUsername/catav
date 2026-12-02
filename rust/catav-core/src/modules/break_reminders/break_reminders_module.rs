//! `Modules/BreakReminders/BreakRemindersModule.swift`.

use crate::animation::clips::ClipSpec;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::mode_tree::ModeSpec;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingKind, SettingSpec};

impl ModuleID {
    pub const BREAK_REMINDERS: ModuleID = ModuleID::new("breakReminders");
}

/// A stretch and a look to suggest a break after a long typing session.
#[derive(Clone, Copy, Debug)]
pub struct BreakRemindersModule;

impl BreakRemindersModule {
    /// Seconds of continuous typing before the nudge.
    pub const EVERY: SettingKey<f64> =
        SettingKey::new(ModuleID::BREAK_REMINDERS, "every", 50.0 * 60.0);
}

impl BehaviorModule for BreakRemindersModule {
    fn id(&self) -> ModuleID {
        ModuleID::BREAK_REMINDERS
    }

    fn title(&self) -> &'static str {
        "Break reminders"
    }

    fn summary(&self) -> &'static str {
        "After long stretches of typing, the cat stretches and looks at you."
    }

    fn enabled_by_default(&self) -> bool {
        false
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![SettingSpec::number(
            Self::EVERY,
            "Every",
            SettingKind::Choice(vec![
                ("25 minutes", 25.0 * 60.0),
                ("50 minutes", 50.0 * 60.0),
                ("1 hour 30 minutes", 90.0 * 60.0),
            ]),
        )]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::break_reminders_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_mode(ModeSpec::break_nudge());
        catalog.add_clip(ClipSpec::big_stretch());
    }
}
