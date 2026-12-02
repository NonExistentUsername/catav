//! `Behavior/Modes/RootBranch.swift`.

use super::mode::Mode;
use super::mode_tree::ModeSpec;

impl ModeSpec {
    /// The root: sets nothing, so every trait starts at its standard.
    pub fn cat() -> ModeSpec {
        ModeSpec::new(Mode::CAT)
    }
}
