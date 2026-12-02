//! `Modules/Popcorn/PopcornSnacking.swift`.

use super::popcorn_fact::{Popcorn, Snack};
use crate::behavior::activity::Activity;
use crate::behavior::activity_picker::ActivityPicker;
use crate::behavior::modes::brain_facts::{ActivityClock, BrainFacts};
use crate::behavior::modes::strategies::ActivityStrategy;

/// While watching: decides when to snack (the projection counts bites and sets the pace). The
/// first bite is 30 s into the session; a quick refill follows soon after the bucket empties.
#[derive(Clone, Copy, Debug)]
pub struct PopcornSnacking;

impl ActivityStrategy for PopcornSnacking {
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
        let p = facts.fact::<Popcorn>();
        let due = p.session_since.is_some() && t >= p.next_snack_at && t >= clock.activity_until;
        if !due {
            return None;
        }
        let a = match (p.snack, p.pieces_left == 0) {
            (Snack::Popcorn, false) => Activity::eat_popcorn(),
            (Snack::Popcorn, true) => Activity::refill_popcorn(),
            (Snack::Tea, false) => Activity::sip_tea(),
            (Snack::Tea, true) => Activity::refill_tea(),
        };
        clock.activity_until = t + a.duration;
        clock.next_activity_at = clock.activity_until + 8.0;
        Some(a)
    }
}
