//! `Animation/Layers/ClipLayer.swift`. Only its trait so far; the layer arrives in Task 6.

use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kneading {
    pub after: Option<f64>,
}

impl Kneading {
    pub const fn new(after: Option<f64>) -> Kneading {
        Kneading { after }
    }
}

impl Trait for Kneading {
    fn standard() -> Kneading {
        Kneading::new(None)
    }
}
