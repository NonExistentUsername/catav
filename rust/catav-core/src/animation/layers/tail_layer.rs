//! `Animation/Layers/TailLayer.swift`. Only its trait so far; the layer arrives in Task 6.

use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TailSway {
    pub amount: f64,
}

impl TailSway {
    pub const fn new(amount: f64) -> TailSway {
        TailSway { amount }
    }
}

impl Trait for TailSway {
    fn standard() -> TailSway {
        TailSway::new(0.11)
    }
}
