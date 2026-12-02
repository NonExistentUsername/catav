//! `Modules/Sleep/AsleepMode.swift`.

use super::sleep_conditions::{NapInForce, SleepDue, StaysAsleep};
use crate::animation::animation_layer::PawPair;
use crate::animation::clips::{Clip, ClipID, ClipKey, ClipSpec, PoseChannel::*};
use crate::animation::layers::blink_layer::Blinking;
use crate::animation::layers::breathing_layer::Breathing;
use crate::animation::layers::ear_flick_layer::EarFlicks;
use crate::animation::layers::mode_pose_layer::{AnticipatesGrab, Smoothing};
use crate::animation::layers::paws_layer::FreePaws;
use crate::animation::layers::tail_layer::TailSway;
use crate::animation::layers::zzz_layer::Zzz;
use crate::animation::pose::Pose;
use crate::behavior::activity::Activity;
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::common_strategies::NeutralPose;
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{StatusText, UsesLifecycle, UsesPose};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec};
use crate::behavior::modes::priority::Rank;
use crate::behavior::modes::strategies::{
    AnimationLifecycle, BrainEffect, FrameRatePreference, ModeLifecycle, PoseContext, PoseStrategy,
};
use crate::behavior::module::ModuleID;
use crate::geom::Point;
use crate::modules::welcome_back::welcome_back_fact::WelcomeBack;

impl ModeSpec {
    /// Curled up asleep, after a long idle or on request (Nap Now).
    pub fn asleep() -> ModeSpec {
        ModeSpec::new(Mode::ASLEEP)
            .with_parent(Mode::CAT)
            .with_traits(vec![
                UsesLifecycle::new(AsleepLifecycle).into(),
                UsesPose::new(AsleepPose).into(),
                Breathing::new(1.25, 4.3, true).into(),
                EarFlicks::new(true).into(),
                Blinking::new(false).into(),
                Smoothing::new(0.25, 0.35).into(),
                FreePaws::new(0.25).into(),
                TailSway::new(0.04).into(),
                Zzz::new(Some(1.2)).into(),
                AnticipatesGrab::new(false).into(),
                AnimationLifecycle::new(true, Some(ClipID::SETTLE_TO_SLEEP), vec![]).into(),
                FrameRatePreference::SLEEPING.into(),
                StatusText::new("Napping").into(),
            ])
            .with_entries(vec![
                // Stays asleep unless carried or called.
                Entry::ranked(StaysAsleep, Rank::SAFETY.above(&[Mode::COVERING_EYES]))
                    .with_from(&[Mode::ASLEEP]),
                // Nap Now beats every mood.
                Entry::ranked(NapInForce, Rank::COMMAND),
                Entry::ranked(SleepDue, Rank::REST),
            ])
    }
}

/// Falling asleep lets go of every key and ends the current activity; waking shows a startle (if a
/// key woke it) or a gentle wake, and reschedules activities. A forced activity other than the wave
/// wakes the cat to idle without a wake gesture.
#[derive(Clone, Copy, Debug)]
pub struct AsleepLifecycle;

impl ModeLifecycle for AsleepLifecycle {
    fn gestures(&self) -> Vec<Gesture> {
        vec![
            Gesture::startle(),
            Gesture::gentle_wake(),
            Gesture::welcome_back(),
        ]
    }

    fn did_enter(&self, _previous: Mode, facts: &mut BrainFacts, t: f64) -> Vec<BrainEffect> {
        facts.asleep_since = Some(t);
        vec![
            BrainEffect::CancelCurrentActivity,
            BrainEffect::ReleaseAllHolds,
        ]
    }

    fn will_exit(&self, _next: Mode, facts: &mut BrainFacts, t: f64) -> Vec<BrainEffect> {
        let since = facts.asleep_since.unwrap_or(t);
        let mut woken = if facts.last_key_at > since || facts.last_keyboard_at > since {
            Gesture::startle()
        } else {
            Gesture::gentle_wake()
        };
        // Back after hours away: a greeting instead of the startle (once per return).
        if facts.config.modules.is_on_id(ModuleID::WELCOME_BACK, true)
            && let Some(r) = facts.fact::<WelcomeBack>().greets_on_waking(since)
        {
            woken = Gesture::welcome_back();
            let mut w = facts.fact::<WelcomeBack>();
            w.greeted_at = Some(r);
            facts.set_fact(w);
        }
        facts.asleep_since = None;
        vec![
            BrainEffect::GestureFirst(woken),
            BrainEffect::RescheduleActivities,
        ]
    }

    fn redirect(&self, forced: &Activity, facts: &mut BrainFacts) -> Option<Mode> {
        if !forced.wakes {
            return None;
        }
        facts.asleep_since = None;
        Some(Mode::IDLE)
    }
}

/// Curled up: head down, body low and round, tail tucked, paws together under the chin.
#[derive(Clone, Copy, Debug)]
pub struct AsleepPose;

impl PoseStrategy for AsleepPose {
    fn base_pose(&self, ctx: &PoseContext) -> (Pose, PawPair<Option<Point>>) {
        let (mut b, _) = NeutralPose.base_pose(ctx);
        b.eye_open = 0.0;
        b.head_offset.dy = 13.0;
        b.head_tilt = -0.12;
        b.body_squash = 0.3;
        b.body_lift = 2.0;
        b.ear_l = 0.32;
        b.ear_r = 0.28;
        b.tail_base = -0.55;
        b.tail_curl = 0.7;
        b.pupil = 0.6;
        b.tail_tuck = 1.0;
        let l = ctx.layout;
        (
            b,
            PawPair::new(
                Some(l.rest_paw_l + Point::new(6.0, -1.0)),
                Some(l.rest_paw_r + Point::new(-6.0, 0.0)),
            ),
        )
    }
}

impl ClipID {
    pub const SETTLE_TO_SLEEP: ClipID = ClipID::new("settleToSleep");
}

impl ClipSpec {
    /// Circles down into a curl as the cat falls asleep.
    pub fn settle_to_sleep() -> ClipSpec {
        ClipSpec::new("settleToSleep", false, |_| {
            Clip::new(
                1.5,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.4, &[(BodyLean, -3.0), (HeadTilt, -0.08)]),
                    ClipKey::new(0.85, &[(BodyLean, 2.5), (HeadTilt, 0.06), (BodyLift, -1.0)]),
                    ClipKey::new(1.5, &[]),
                ],
            )
        })
    }
}
