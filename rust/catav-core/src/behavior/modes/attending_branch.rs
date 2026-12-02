//! `Behavior/Modes/AttendingBranch.swift`.

use super::common_strategies::LookAtUser;
use super::mode::Mode;
use super::mode_traits::UsesGaze;
use super::mode_tree::ModeSpec;

impl ModeSpec {
    /// Something about the person has the cat's attention (a password, a stroke, a break).
    pub fn attending() -> ModeSpec {
        ModeSpec::new(Mode::ATTENDING)
            .with_parent(Mode::AWAKE)
            .with_traits(vec![UsesGaze::new(LookAtUser).into()])
    }
}
