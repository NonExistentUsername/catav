//! `Behavior/Props.swift`. Only `PropID` so far (`PropPose` needs it); the rest arrives with the brain (Task 5).

use std::fmt;

/// Names an object the cat can have beside it or on it (a popcorn bucket, headphones, ...).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct PropID(&'static str);

impl PropID {
    pub const fn new(name: &'static str) -> PropID {
        PropID(name)
    }

    pub fn name(&self) -> &'static str {
        self.0
    }
}

impl fmt::Display for PropID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}
