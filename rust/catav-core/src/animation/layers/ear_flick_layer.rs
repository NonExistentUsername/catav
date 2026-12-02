//! `Animation/Layers/EarFlickLayer.swift`. Only its trait so far; the layer arrives in Task 6.

use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EarFlicks {
    pub on: bool,
}

impl EarFlicks {
    pub const fn new(on: bool) -> EarFlicks {
        EarFlicks { on }
    }
}

impl Trait for EarFlicks {
    fn standard() -> EarFlicks {
        EarFlicks::new(false)
    }
}
