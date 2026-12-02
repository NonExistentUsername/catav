//! `Behavior/Modes/Conditions.swift`: the conditions of the core transitions; the feature modules
//! keep their own.

use super::brain_facts::BrainFacts;
use super::strategies::Condition;
use crate::behavior::cat_brain::CatBrain;

/// The person is carrying the cat (⌥-drag).
#[derive(Clone, Copy, Debug)]
pub struct IsDragged;

impl Condition for IsDragged {
    fn holds(&self, f: &BrainFacts, _t: f64) -> bool {
        f.dragged
    }
}

/// Secure Input is on (a password field has focus) and the keyboard is in use.
#[derive(Clone, Copy, Debug)]
pub struct SecureInputWatched;

impl Condition for SecureInputWatched {
    fn holds(&self, f: &BrainFacts, t: f64) -> bool {
        f.secure_on && t - f.last_keyboard_at < CatBrain::COVER_WINDOW
    }
}

/// A key came in within the typing window.
#[derive(Clone, Copy, Debug)]
pub struct KeyedRecently;

impl Condition for KeyedRecently {
    fn holds(&self, f: &BrainFacts, t: f64) -> bool {
        t - f.last_key_at < CatBrain::TYPING_WINDOW
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Always;

impl Condition for Always {
    fn holds(&self, _f: &BrainFacts, _t: f64) -> bool {
        true
    }
}
