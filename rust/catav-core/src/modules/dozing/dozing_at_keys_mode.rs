//! `Modules/Dozing/DozingAtKeysMode.swift`.

use super::doze_fact::Doze;
use crate::animation::animation_layer::PawPair;
use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::animation::layers::blink_layer::Blinking;
use crate::animation::layers::breathing_layer::Breathing;
use crate::animation::layers::zzz_layer::Zzz;
use crate::animation::pose::Pose;
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::common_strategies::{HoldOffActivities, LookAtLastKey};
use crate::behavior::modes::conditions::KeyedRecently;
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{
    ShowsFocus, StatusText, UsesActivities, UsesGaze, UsesLifecycle, UsesPose,
};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec};
use crate::behavior::modes::priority::{Priority, Rank};
use crate::behavior::modes::strategies::{
    AnimationLifecycle, BrainEffect, Condition, FrameRatePreference, ModeLifecycle, PoseContext,
    PoseStrategy,
};
use crate::behavior::modes::typing_mode::TypingPose;
use crate::geom::Point;
use std::sync::LazyLock;

impl Mode {
    pub const DOZING_AT_KEYS: Mode = Mode::new("dozingAtKeys");
}

/// Typing on and dozing: the doze cycle says so and the keys are still coming.
#[derive(Clone, Copy, Debug)]
pub struct DozingNow;

impl Condition for DozingNow {
    fn holds(&self, f: &BrainFacts, t: f64) -> bool {
        KeyedRecently.holds(f, t)
            && f.fact::<Doze>()
                .dozing_until
                .map(|until| t < until)
                .unwrap_or(false)
    }
}

impl ModeSpec {
    /// Asleep at the keys: eyes shut, head drooping, a small Zzz; the paws keep typing every key
    /// (the key mirror doesn't care about the mood). Typing's sibling (a mode with children can't
    /// be entered), so it repeats typing's activity, gaze and frame-rate traits. Leaving it, the
    /// cat starts awake.
    pub fn dozing_at_keys() -> ModeSpec {
        ModeSpec::new(Mode::DOZING_AT_KEYS)
            .with_parent(Mode::AWAKE)
            .with_traits(vec![
                UsesActivities::new(HoldOffActivities::new(true)).into(),
                UsesGaze::new(LookAtLastKey).into(),
                AnimationLifecycle::new(true, None, vec![]).into(),
                FrameRatePreference::ACTIVE.into(),
                UsesPose::new(DozingAtKeysPose).into(),
                UsesLifecycle::new(DozingLifecycle).into(),
                Zzz::new(Some(2.0)).into(),
                Blinking::new(false).into(),
                Breathing::new(1.2, 4.0, false).into(),
                ShowsFocus::new(false).into(),
                StatusText::new("Typing in its sleep").into(),
            ])
            .with_entries(vec![
                Entry::ranked(DozingNow, Rank::WORK.above(&[Mode::TYPING]))
                    .with_from(&[Mode::TYPING, Mode::DOZING_AT_KEYS]),
            ])
    }
}

/// Eyes closed, head sunk and tipped, ears relaxed.
#[derive(Clone, Copy, Debug)]
pub struct DozingAtKeysPose;

impl PoseStrategy for DozingAtKeysPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, paws) = TypingPose.base_pose(&PoseContext::new(ctx.layout, ctx.now, false));
        b.eye_open = 0.0;
        b.head_offset.dy = 6.0;
        b.head_tilt = -0.06;
        b.ear_l = 0.25;
        b.ear_r = 0.25;
        b.lid_tilt = 0.15;
        b.pupil = 0.6;
        (b, paws)
    }
}

/// Leaving the doze, however it ends, wakes the cycle (1–3 minutes alert). Back to typing, idle,
/// drowsy or picked up, the cat starts awake; into a password field (eyes covered), a break nudge
/// or Nap Now, that mode's own motion plays instead.
#[derive(Clone, Copy, Debug)]
pub struct DozingLifecycle;

impl DozingLifecycle {
    pub(crate) const STARTS_AWAKE_INTO: [Mode; 4] =
        [Mode::TYPING, Mode::IDLE, Mode::DROWSY, Mode::DRAGGED];
}

impl ModeLifecycle for DozingLifecycle {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::caught_napping()]
    }

    fn will_exit(&self, next: Mode, facts: &mut BrainFacts, t: f64) -> Vec<BrainEffect> {
        let seed = facts.seed;
        let mut d = facts.fact::<Doze>();
        d.wake(t, seed);
        facts.set_fact(d);
        if Self::STARTS_AWAKE_INTO.contains(&next) {
            vec![BrainEffect::GestureFirst(Gesture::caught_napping())]
        } else {
            vec![]
        }
    }
}

static CAUGHT_NAPPING: LazyLock<Gesture> = LazyLock::new(|| {
    Gesture::new(
        "caughtNapping",
        ClipSpec::new("caughtNapping", false, |_| {
            Clip::new(
                0.9,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(
                        0.08,
                        &[
                            (EyeOpen, 0.25),
                            (HeadY, -3.0),
                            (EarL, -0.4),
                            (EarR, -0.4),
                            (Pupil, 0.3),
                        ],
                    ),
                    ClipKey::new(
                        0.25,
                        &[
                            (EyeOpen, 0.2),
                            (HeadY, -2.0),
                            (HeadTilt, 0.1),
                            (EarL, -0.3),
                            (EarR, -0.3),
                        ],
                    ),
                    ClipKey::new(
                        0.4,
                        &[
                            (EyeOpen, 0.15),
                            (HeadY, -1.5),
                            (HeadTilt, -0.1),
                            (EarL, -0.2),
                            (EarR, -0.2),
                        ],
                    ),
                    ClipKey::new(0.55, &[(EyeOpen, 0.1), (HeadY, -0.8)]),
                    ClipKey::new(0.7, &[(EyeOpen, -1.0)]),
                    ClipKey::new(0.9, &[]),
                ],
            )
        }),
    )
    .with_priority(Priority::WORK)
});

impl Gesture {
    /// Caught napping: eyes snap wide, head jerks up, ears perk, a quick shake and a blink.
    pub fn caught_napping() -> Gesture {
        CAUGHT_NAPPING.clone()
    }
}
