//! `Modules/BreakReminders/BreakRemindersModule.swift`. Only its id and the option `BrainConfig`
//! reads so far; the module arrives in Task 8.

use crate::behavior::module::ModuleID;
use crate::behavior::module_settings::SettingKey;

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
