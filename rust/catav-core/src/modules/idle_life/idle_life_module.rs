//! `Modules/IdleLife/IdleLifeModule.swift`. Only its id so far (`FollowPointer` reads its
//! switch); the module arrives in Task 8.

use crate::behavior::module::ModuleID;

impl ModuleID {
    pub const IDLE_LIFE: ModuleID = ModuleID::new("idleLife");
}
