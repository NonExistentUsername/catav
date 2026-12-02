//! `Behavior/Modes/Priority.swift`.

use super::mode::Mode;
use std::fmt;
use std::ops::{Add, Sub};

/// How strongly a transition (or a gesture) claims the cat: the tree tries transitions from the
/// highest priority down, and the first whose condition holds wins. Named bands keep behaviors from
/// different modules in a sensible order. Within a band, a mood's entry is placed by `Rank` (the
/// moods it beats and yields to) and numbered by the tree, from the band's base up to +40, so it
/// never reaches the next band. Bands are 100 apart, except `COMMAND`, halfway between
/// `ATTENTION` and `SAFETY` (it is `ATTENTION + 50`). A fixed number (`AMBIENT - 40`) is for
/// tests and gestures; outside a band's ranked range. No two transitions in a tree may share a
/// priority: a tie is rejected when the catalog is built.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Priority {
    pub value: i64,
}

impl Priority {
    pub const fn new(value: i64) -> Priority {
        Priority { value }
    }

    /// The cat is being handled (carried).
    pub const PHYSICAL: Priority = Priority::new(900);
    /// Privacy and safety (eyes covered at a password).
    pub const SAFETY: Priority = Priority::new(800);
    /// A command from the person (Nap Now): outranks every mood, below only being carried and privacy.
    pub const COMMAND: Priority = Priority::new(750);
    /// The person engages the cat directly (petting).
    pub const ATTENTION: Priority = Priority::new(700);
    /// Looking after the person (break nudge).
    pub const WELLBEING: Priority = Priority::new(600);
    /// Typing along.
    pub const WORK: Priority = Priority::new(500);
    /// Sleep.
    pub const REST: Priority = Priority::new(400);
    /// Background moods (drowsy, and later evening, music …).
    pub const AMBIENT: Priority = Priority::new(300);
    /// What the cat does when nothing else applies (idle).
    pub const FALLBACK: Priority = Priority::new(100);

    /// This band, beating `modes`.
    pub fn above(self, modes: &[Mode]) -> Rank {
        let mut r = Rank::new(self);
        for m in modes {
            r = r.above(&[*m]);
        }
        r
    }

    /// This band, yielding to `modes`.
    pub fn below(self, modes: &[Mode]) -> Rank {
        let mut r = Rank::new(self);
        for m in modes {
            r = r.below(&[*m]);
        }
        r
    }
}

impl Add<i64> for Priority {
    type Output = Priority;
    fn add(self, offset: i64) -> Priority {
        Priority::new(self.value + offset)
    }
}

impl Sub<i64> for Priority {
    type Output = Priority;
    fn sub(self, offset: i64) -> Priority {
        Priority::new(self.value - offset)
    }
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.value)
    }
}

/// Where a mood's entry sits: a band, and the moods (with entries in the same band) it beats or
/// yields to — `Rank::REST.above(&[Mode::ASLEEP]).below(&[Mode::WATCHING_VIDEO])`. The tree
/// numbers each band's ranked entries from the band's base upward and reports any two it can't
/// order ("say which wins"). A relation to a mood this catalog doesn't have (its module isn't in
/// it) is moot.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rank {
    pub band: Priority,
    /// Moods this entry beats.
    pub(crate) above: Vec<Mode>,
    /// Moods this entry yields to.
    pub(crate) below: Vec<Mode>,
}

impl Rank {
    pub const fn new(band: Priority) -> Rank {
        Rank {
            band,
            above: Vec::new(),
            below: Vec::new(),
        }
    }

    pub fn above(&self, modes: &[Mode]) -> Rank {
        let mut r = self.clone();
        r.above.extend_from_slice(modes);
        r
    }

    pub fn below(&self, modes: &[Mode]) -> Rank {
        let mut r = self.clone();
        r.below.extend_from_slice(modes);
        r
    }

    pub const PHYSICAL: Rank = Rank::new(Priority::PHYSICAL);
    pub const SAFETY: Rank = Rank::new(Priority::SAFETY);
    pub const COMMAND: Rank = Rank::new(Priority::COMMAND);
    pub const ATTENTION: Rank = Rank::new(Priority::ATTENTION);
    pub const WELLBEING: Rank = Rank::new(Priority::WELLBEING);
    pub const WORK: Rank = Rank::new(Priority::WORK);
    pub const REST: Rank = Rank::new(Priority::REST);
    pub const AMBIENT: Rank = Rank::new(Priority::AMBIENT);
    pub const FALLBACK: Rank = Rank::new(Priority::FALLBACK);
}

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.band)?;
        let names = |modes: &[Mode]| {
            modes
                .iter()
                .map(|m| m.name())
                .collect::<Vec<_>>()
                .join(", ")
        };
        if !self.above.is_empty() {
            write!(f, " above {}", names(&self.above))?;
        }
        if !self.below.is_empty() {
            write!(f, " below {}", names(&self.below))?;
        }
        Ok(())
    }
}
