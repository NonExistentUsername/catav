//! `Behavior/Decision.swift`.

use super::activity::Activity;
use super::gesture::Gesture;
use super::modes::mode::Mode;
use super::modes::priority::Priority;
use std::fmt;

/// Why a gesture was not played.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum HoldReason {
    Typing,
    Budget,
}

impl HoldReason {
    /// Swift's `rawValue`.
    pub fn raw_value(self) -> &'static str {
        match self {
            HoldReason::Typing => "typing",
            HoldReason::Budget => "budget",
        }
    }
}

/// One thing the brain decided, and why. Recorded only while tracing (`CatBrain::tracing`).
#[derive(Clone, PartialEq, Debug)]
pub enum Decision {
    /// The mode changed because this transition's condition held.
    ModeChanged {
        from: Mode,
        to: Mode,
        priority: Priority,
        condition: &'static str,
    },
    /// A requested activity woke the cat into this mode.
    Redirected {
        to: Mode,
        by: Activity,
    },
    ActivityStarted {
        activity: Activity,
        requested: bool,
    },
    /// `by` is the reaction rule's type name, or "lifecycle" for a mode's entry/exit gesture.
    GesturePlayed {
        gesture: Gesture,
        by: &'static str,
    },
    GestureHeldBack {
        gesture: Gesture,
        by: &'static str,
        reason: HoldReason,
    },
}

impl fmt::Display for Decision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Decision::ModeChanged {
                from,
                to,
                priority,
                condition,
            } => write!(f, "mode {from} → {to} ({priority} {condition})"),
            Decision::Redirected { to, by } => write!(f, "woke into {to} for {by}"),
            Decision::ActivityStarted {
                activity,
                requested,
            } => write!(
                f,
                "started {activity}{}",
                if *requested { " (requested)" } else { "" }
            ),
            Decision::GesturePlayed { gesture, by } => write!(f, "played {gesture} (by {by})"),
            Decision::GestureHeldBack {
                gesture,
                by,
                reason,
            } => write!(f, "held back {gesture} (by {by}): {}", reason.raw_value()),
        }
    }
}
