//! `Animation/Layers/ModePoseLayer.swift`. Only its traits so far; the layer arrives in Task 6.

use crate::behavior::modes::r#trait::Trait;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Smoothing {
    pub eye_half_life: f64,
    pub body_half_life: f64,
}

impl Smoothing {
    pub const fn new(eye_half_life: f64, body_half_life: f64) -> Smoothing {
        Smoothing {
            eye_half_life,
            body_half_life,
        }
    }
}

impl Trait for Smoothing {
    /// Swift's defaults: `eyeHalfLife: 0.07, bodyHalfLife: 0.14`.
    fn standard() -> Smoothing {
        Smoothing::new(0.07, 0.14)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AnticipatesGrab {
    pub on: bool,
}

impl AnticipatesGrab {
    pub const fn new(on: bool) -> AnticipatesGrab {
        AnticipatesGrab { on }
    }
}

impl Trait for AnticipatesGrab {
    fn standard() -> AnticipatesGrab {
        AnticipatesGrab::new(true)
    }
}
