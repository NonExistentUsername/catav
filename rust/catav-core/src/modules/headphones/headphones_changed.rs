//! `Modules/Headphones/HeadphonesChanged.swift`.

use crate::behavior::senses::stimulus::Stimulus;

/// The Mac's sound started or stopped going to headphones. Only yes or no: never which device.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HeadphonesChanged {
    pub on: bool,
}

impl Stimulus for HeadphonesChanged {}
