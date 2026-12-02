//! `Modules/Sleep/SleepModule.swift`. Only its id and the option `BrainConfig` reads so far; the
//! module arrives in Task 8.

use crate::behavior::module::ModuleID;
use crate::behavior::module_settings::SettingKey;

impl ModuleID {
    pub const SLEEP: ModuleID = ModuleID::new("sleep");
}

/// Dozing off: drowsy when the person is away, asleep after a while (or on Nap Now), and the
/// startle or gentle wake.
#[derive(Clone, Copy, Debug)]
pub struct SleepModule;

impl SleepModule {
    /// Seconds without input before the cat falls asleep (halved at bedtime; drowsy at half that,
    /// at most a minute).
    pub const FALL_ASLEEP_AFTER: SettingKey<f64> =
        SettingKey::new(ModuleID::SLEEP, "fallAsleepAfter", 120.0);
}
