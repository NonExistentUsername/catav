//! `Behavior/CapsLockLight.swift` (its drawing is phase 2).

use super::modes::brain_facts::BrainFacts;
use super::props::{Prop, PropID};

impl PropID {
    pub const CAPS_LOCK_LIGHT: PropID = PropID::new("capsLockLight");
}

/// The little green light on the Caps Lock key, as on a real Mac, while Caps Lock is on. Part of the
/// keyboard (core, always on). Green, so it never reads as a pressed key (those light in the eye color).
#[derive(Clone, Copy, Debug)]
pub struct CapsLockLight;

impl Prop for CapsLockLight {
    fn id(&self) -> PropID {
        PropID::CAPS_LOCK_LIGHT
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        if facts.caps_lock { Some(1.0) } else { None }
    }
}
