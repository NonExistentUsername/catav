//! `Modules/Reactions/CopyChip.swift`: the props' logic (their drawings are phase 2).

use super::shortcuts::Shortcuts;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const COPY_CHIP: PropID = PropID::new("copyChip");
    pub const PASTE_RIPPLE: PropID = PropID::new("pasteRipple");
}

/// The copied chip in the cat's left paw, while it holds it (up to a minute after ⌘C or ⌘X).
#[derive(Clone, Copy, Debug)]
pub struct CopyChip;

impl Prop for CopyChip {
    fn id(&self) -> PropID {
        PropID::COPY_CHIP
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        if facts.fact::<Shortcuts>().holding_chip(t) {
            Some(1.0)
        } else {
            None
        }
    }
}

/// A soft ring on the keyboard where the chip was patted down (half a second after ⌘V).
#[derive(Clone, Copy, Debug)]
pub struct PasteRipple;

impl PasteRipple {
    pub const LENGTH: f64 = 0.5;
}

impl Prop for PasteRipple {
    fn id(&self) -> PropID {
        PropID::PASTE_RIPPLE
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        let p = facts.fact::<Shortcuts>().pasted_at?;
        if t - p < Self::LENGTH {
            Some((t - p) / Self::LENGTH)
        } else {
            None
        }
    }
}
