//! `Behavior/Modes/AwakeBranch.swift`.

use super::mode::Mode;
use super::mode_tree::ModeSpec;

impl ModeSpec {
    /// Awake: attending to the person, typing along, or resting.
    pub fn awake() -> ModeSpec {
        ModeSpec::new(Mode::AWAKE).with_parent(Mode::CAT)
    }
}
