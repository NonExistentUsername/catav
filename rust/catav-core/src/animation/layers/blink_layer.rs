//! `Animation/Layers/BlinkLayer.swift`. Only its trait so far; the layer arrives in Task 6.

use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Blinking {
    pub on: bool,
}

impl Blinking {
    pub const fn new(on: bool) -> Blinking {
        Blinking { on }
    }
}

impl Trait for Blinking {
    fn standard() -> Blinking {
        Blinking::new(true)
    }
}
