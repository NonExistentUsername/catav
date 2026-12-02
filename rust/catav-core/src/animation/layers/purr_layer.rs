//! `Animation/Layers/PurrLayer.swift`. Only its trait so far; the layer arrives in Task 6.

use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PurrTremble {
    pub on: bool,
}

impl PurrTremble {
    pub const fn new(on: bool) -> PurrTremble {
        PurrTremble { on }
    }
}

impl Trait for PurrTremble {
    fn standard() -> PurrTremble {
        PurrTremble::new(false)
    }
}
