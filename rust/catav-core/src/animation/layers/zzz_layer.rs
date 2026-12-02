//! `Animation/Layers/ZzzLayer.swift`. Only its trait so far; the layer arrives in Task 6.

use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Zzz {
    pub after: Option<f64>,
}

impl Zzz {
    pub const fn new(after: Option<f64>) -> Zzz {
        Zzz { after }
    }
}

impl Trait for Zzz {
    fn standard() -> Zzz {
        Zzz::new(None)
    }
}
