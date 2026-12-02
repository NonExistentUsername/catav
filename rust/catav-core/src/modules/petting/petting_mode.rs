//! `Modules/Petting/PettingMode.swift`. Only the knead clip's id so far (the catalog checks it for
//! any mode that kneads); the mode and the clip arrive in Task 8.

use crate::animation::clips::ClipID;

impl ClipID {
    pub const KNEAD: ClipID = ClipID::new("knead");
}
