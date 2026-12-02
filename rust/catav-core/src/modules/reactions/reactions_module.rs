//! `Modules/Reactions/ReactionsModule.swift`. Only its id so far (`BrainConfig` reads its
//! switch); the module arrives in Task 8.

use crate::behavior::module::ModuleID;

impl ModuleID {
    pub const REACTIONS: ModuleID = ModuleID::new("reactions");
}
