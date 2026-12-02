//! `Behavior/PawPlanner.swift`. Only `Paw` so far; the planner arrives with the brain (Task 5).

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Paw {
    Left,
    Right,
}

impl Paw {
    /// Swift's `CaseIterable.allCases`.
    pub const ALL: [Paw; 2] = [Paw::Left, Paw::Right];

    pub fn other(self) -> Paw {
        if self == Paw::Left {
            Paw::Right
        } else {
            Paw::Left
        }
    }
}
