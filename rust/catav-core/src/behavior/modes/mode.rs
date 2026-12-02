//! `Behavior/Modes/Mode.swift`.

use std::fmt;

/// Names a node of the behavior tree. Leaves are what the brain reports as the cat's mode; branch
/// nodes group them and share strategies with their children. A string name (not an enum) so a new
/// mode can be declared in its own file.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Mode(&'static str);

impl Mode {
    pub const fn new(name: &'static str) -> Mode {
        Mode(name)
    }

    pub fn name(&self) -> &'static str {
        self.0
    }

    // Leaves.
    pub const TYPING: Mode = Mode("typing");
    pub const IDLE: Mode = Mode("idle");
    pub const DROWSY: Mode = Mode("drowsy");
    pub const ASLEEP: Mode = Mode("asleep");
    pub const PETTING: Mode = Mode("petting");
    pub const COVERING_EYES: Mode = Mode("coveringEyes");
    pub const BREAK_NUDGE: Mode = Mode("breakNudge");
    pub const DRAGGED: Mode = Mode("dragged");

    // Branches.
    pub const CAT: Mode = Mode("cat");
    pub const AWAKE: Mode = Mode("awake");
    pub const ATTENDING: Mode = Mode("attending");
    pub const RESTING: Mode = Mode("resting");
}

impl fmt::Display for Mode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
