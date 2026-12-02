//! `Animation/Layers/PawsLayer.swift`. Only its trait so far; the layer arrives in Task 6.

use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FreePaws {
    pub half_life: f64,
}

impl FreePaws {
    pub const fn new(half_life: f64) -> FreePaws {
        FreePaws { half_life }
    }
}

impl Trait for FreePaws {
    fn standard() -> FreePaws {
        FreePaws::new(0.1)
    }
}
