//! `Animation/Layers/BreathingLayer.swift`. Only its trait so far; the layer arrives in Task 6.

use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Breathing {
    pub scale: f64,
    pub period: f64,
    pub sighs: bool,
}

impl Breathing {
    pub const fn new(scale: f64, period: f64, sighs: bool) -> Breathing {
        Breathing {
            scale,
            period,
            sighs,
        }
    }
}

impl Trait for Breathing {
    /// Swift's defaults: `scale: 1, period: 3.0, sighs: false`.
    fn standard() -> Breathing {
        Breathing::new(1.0, 3.0, false)
    }
}
