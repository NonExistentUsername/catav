//! `Behavior/Modes/IdleMode.swift`.

use super::conditions::Always;
use super::mode::Mode;
use super::mode_traits::StatusText;
use super::mode_tree::{Entry, ModeSpec};
use super::priority::Rank;

impl ModeSpec {
    /// Sitting with the person, watching the pointer, with occasional activities.
    pub fn idle() -> ModeSpec {
        ModeSpec::new(Mode::IDLE)
            .with_parent(Mode::RESTING)
            .with_traits(vec![StatusText::new("Keeping you company").into()])
            .with_entries(vec![Entry::ranked(Always, Rank::FALLBACK)])
    }
}
