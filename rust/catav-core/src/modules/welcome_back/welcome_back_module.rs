//! `Modules/WelcomeBack/WelcomeBackModule.swift`. Only its id so far (Sleep's `AsleepLifecycle`
//! reads its switch); the module arrives in Task 9.

use crate::behavior::module::ModuleID;

impl ModuleID {
    pub const WELCOME_BACK: ModuleID = ModuleID::new("welcomeBack");
}
