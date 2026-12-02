//! `Modules/Petting/PettingModule.swift`. Only its id and option keys so far (the settings store's
//! legacy keys name them); the module arrives in Task 8.

use crate::behavior::module::ModuleID;
use crate::behavior::module_settings::SettingKey;

impl ModuleID {
    pub const PETTING: ModuleID = ModuleID::new("petting");
}

/// Being stroked: purring and kneading.
#[derive(Clone, Copy, Debug)]
pub struct PettingModule;

impl PettingModule {
    pub const PURR: SettingKey<bool> = SettingKey::new(ModuleID::PETTING, "purr", false);
    pub const PURR_VOLUME: SettingKey<f64> = SettingKey::new(ModuleID::PETTING, "purrVolume", 0.5);
}
