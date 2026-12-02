//! `Modules/Headphones/PutOnHeadphones.swift`.

use super::headphones_changed::HeadphonesChanged;
use super::headphones_fact::HeadphonesWorn;
use crate::animation::clips::{
    Clip, ClipKey, ClipMarker, ClipSpec, PoseChannel, PoseChannel::*, merging,
};
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::priority::Priority;
use crate::behavior::reactions::reaction_rule::ReactionRule;
use crate::behavior::senses::stimulus::Stimulus;
use std::sync::LazyLock;

static PUT_ON_HEADPHONES: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "putOnHeadphones",
        ClipSpec::new("putOnHeadphones", false, |a| {
            let up: &[(PoseChannel, f64)] = &[
                (PawLWeight, 1.0),
                (PawRWeight, 1.0),
                (HeadY, -1.0),
                (EarL, 0.3),
                (EarR, 0.3),
                (EyeOpen, -0.2),
            ];
            Clip::new(
                0.9,
                vec![
                    ClipKey::new(0.0, &[]),
                    // out to the sides first, clear of the eyes
                    ClipKey::new(0.3, up)
                        .paw_l(a.paw_l(63.0, 68.0))
                        .paw_r(a.paw_r(137.0, 68.0)),
                    ClipKey::new(0.45, &merging(up, &[(EarL, 0.2), (EarR, 0.2)]))
                        .paw_l(a.paw_l(65.0, 52.0))
                        .paw_r(a.paw_r(135.0, 52.0)),
                    ClipKey::new(
                        0.62,
                        &[
                            (PawLWeight, 0.4),
                            (PawRWeight, 0.4),
                            (EyeSmile, 0.3),
                            (EyeOpen, -0.3),
                        ],
                    ),
                    ClipKey::new(0.76, &[(EyeOpen, -0.75), (EyeSmile, 0.45)]),
                    ClipKey::new(0.9, &[]),
                ],
            )
            .with_markers(vec![ClipMarker::new("on", 0.45)])
        }),
    )
    .with_priority(Priority::AMBIENT)
});

impl Gesture {
    /// Both paws to the ears; the headphones snap on at "on"; a content slow blink.
    pub fn put_on_headphones() -> Gesture {
        PUT_ON_HEADPHONES.clone()
    }
}

/// Puts the headphones on with a little flourish when the person starts wearing theirs and the cat
/// is awake. Ambient: held back while typing, and rate-limited by the attention budget.
#[derive(Clone, Copy, Debug)]
pub struct PutOnHeadphonesRule;

impl ReactionRule for PutOnHeadphonesRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::put_on_headphones()]
    }

    fn react(&self, stimulus: &dyn Stimulus, facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        let s = stimulus.get::<HeadphonesChanged>()?;
        if !s.on || facts.fact::<HeadphonesWorn>().on || facts.asleep_since.is_some() {
            return None;
        }
        Some(Gesture::put_on_headphones())
    }
}
