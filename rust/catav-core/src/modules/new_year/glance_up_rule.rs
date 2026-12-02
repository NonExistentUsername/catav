//! `Modules/NewYear/GlanceUpRule.swift`.

use super::new_year_fact::NewYearFact;
use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel, PoseChannel::*};
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::priority::Priority;
use crate::behavior::reactions::reaction_rule::ReactionRule;
use std::sync::LazyLock;

/// A quick look up at a firework to one side (`side` −1 left, 1 right): eyes wide, ears perked,
/// head lifted a little.
fn glance_clip(name: &'static str, side: f64) -> ClipSpec {
    ClipSpec::new(name, false, move |_| {
        let look: &[(PoseChannel, f64)] = &[
            (GazeX, 0.6 * side),
            (GazeY, -0.75),
            (EyeOpen, 0.15),
            (Pupil, 0.25),
            (EarL, -0.2),
            (EarR, -0.2),
            (HeadY, -1.4),
            (HeadX, 0.8 * side),
            (HeadTilt, 0.04 * side),
        ];
        Clip::new(
            1.4,
            vec![
                ClipKey::new(0.0, &[]),
                ClipKey::new(0.22, look),
                ClipKey::new(1.0, look),
                ClipKey::new(1.4, &[]),
            ],
        )
    })
}

static GLANCE_UP_LEFT: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new("glanceUpLeft", glance_clip("glanceUpLeft", -1.0)).with_priority(Priority::AMBIENT)
});

static GLANCE_UP_RIGHT: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new("glanceUpRight", glance_clip("glanceUpRight", 1.0))
        .with_priority(Priority::AMBIENT)
});

impl Gesture {
    /// A quick look up at a firework to the left: eyes wide, ears perked, head lifted a little.
    pub fn glance_up_left() -> Gesture {
        GLANCE_UP_LEFT.clone()
    }

    /// The same, to the right.
    pub fn glance_up_right() -> Gesture {
        GLANCE_UP_RIGHT.clone()
    }
}

/// The cat glances up at each burst while it's awake. An ambient gesture: rate-limited, and never
/// while the person types.
#[derive(Clone, Copy, Debug)]
pub struct GlanceUpRule;

impl ReactionRule for GlanceUpRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::glance_up_left(), Gesture::glance_up_right()]
    }

    fn tick(&self, facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        let b = facts.fact::<NewYearFact>().burst_now?;
        if facts.asleep_since.is_some() {
            return None;
        }
        Some(if b.right {
            Gesture::glance_up_right()
        } else {
            Gesture::glance_up_left()
        })
    }
}
