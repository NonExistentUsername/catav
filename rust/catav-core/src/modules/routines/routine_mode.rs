//! `Modules/Routines/RoutineMode.swift`.

use super::routines_fact::{Routine, Routines};
use crate::behavior::activity::Activity;
use crate::behavior::activity_picker::ActivityPicker;
use crate::behavior::modes::brain_facts::{ActivityClock, BrainFacts};
use crate::behavior::modes::common_strategies::LookNowhere;
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_traits::{StatusText, UsesActivities, UsesGaze, UsesLifecycle};
use crate::behavior::modes::mode_tree::{Entry, ModeSpec};
use crate::behavior::modes::priority::Rank;
use crate::behavior::modes::strategies::{
    ActivityStrategy, AnimationLifecycle, BrainEffect, Condition, ModeLifecycle,
};

impl Mode {
    pub const ROUTINE: Mode = Mode::new("routine");
}

/// A routine is due (or playing).
#[derive(Clone, Copy, Debug)]
pub struct RoutineDue;

impl Condition for RoutineDue {
    fn holds(&self, f: &BrainFacts, _t: f64) -> bool {
        f.fact::<Routines>().due.is_some()
    }
}

impl ModeSpec {
    /// Busy with a routine of its own: plays it at once, and looks at what it's doing. Above sleep
    /// (a due routine has called a sleeping cat up) and below typing, petting, a video (`REST +
    /// 20`) and midnight. However it's left (the routine's end, the pointer, a stroke, a key, Nap
    /// Now), the routine stops there and then: its clip, its props and a duck all end together.
    pub fn routine() -> ModeSpec {
        ModeSpec::new(Mode::ROUTINE)
            .with_parent(Mode::RESTING)
            .with_traits(vec![
                UsesActivities::new(RoutineActivities).into(),
                UsesGaze::new(LookNowhere).into(),
                UsesLifecycle::new(RoutineLifecycle).into(),
                AnimationLifecycle::new(
                    false,
                    None,
                    Routine::ALL.iter().map(|r| r.activity().clip).collect(),
                )
                .into(),
                StatusText::new("Taking care of itself").into(),
            ])
            .with_entries(vec![Entry::ranked(
                RoutineDue,
                Rank::REST
                    .above(&[Mode::ASLEEP])
                    .below(&[Mode::WATCHING_VIDEO]),
            )])
    }
}

/// Leaving the routine mood ends the routine: nothing due or playing, the activity cancelled.
#[derive(Clone, Copy, Debug)]
pub struct RoutineLifecycle;

impl ModeLifecycle for RoutineLifecycle {
    fn will_exit(&self, _next: Mode, facts: &mut BrainFacts, _t: f64) -> Vec<BrainEffect> {
        let mut r = facts.fact::<Routines>();
        r.due = None;
        r.playing = None;
        r.playing_since = None;
        r.playing_until = None;
        facts.set_fact(r);
        vec![BrainEffect::CancelCurrentActivity]
    }
}

/// Starts the due routine's activity as soon as the cat is free.
#[derive(Clone, Copy, Debug)]
pub struct RoutineActivities;

impl ActivityStrategy for RoutineActivities {
    fn cancels_current_activity(&self) -> bool {
        false
    }

    fn tick(
        &self,
        clock: &mut ActivityClock,
        _picker: &mut ActivityPicker,
        facts: &BrainFacts,
        t: f64,
    ) -> Option<Activity> {
        let r = facts.fact::<Routines>();
        let due = r.due?;
        let free = r.playing_until.is_none() && t >= clock.activity_until;
        if !free {
            return None;
        }
        let a = due.activity();
        clock.activity_until = t + a.duration;
        clock.next_activity_at = clock.activity_until + 8.0;
        Some(a)
    }
}
