//! `Modules/Routines/RoutineProps.swift`: the props' logic (`FoodBowlDrawing`,
//! `LitterPuffsDrawing` and `PaperClipDrawing`, with their particle seeds and paths, are phase 2).

use super::routines_fact::{Routine, Routines};
use crate::behavior::activity::Activity;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};
use crate::math::{max, min};

impl PropID {
    pub const FOOD_BOWL: PropID = PropID::new("foodBowl");
    pub const LITTER_PUFFS: PropID = PropID::new("litterPuffs");
    pub const PAPER_CLIP: PropID = PropID::new("paperClip");
}

/// When `routine` is really playing at `t` (anything that ends the activity — Nap Now, typing —
/// takes its prop), the time it ends.
fn playing_until(routine: Routine, facts: &BrainFacts, t: f64) -> Option<f64> {
    let r = facts.fact::<Routines>();
    if r.playing != Some(routine) {
        return None;
    }
    let until = r.playing_until?;
    if t < until && facts.activity.activity_until > t {
        Some(until)
    } else {
        None
    }
}

/// The food bowl on the keyboard's top edge while the cat eats; its fill is the kibble left.
#[derive(Clone, Copy, Debug)]
pub struct FoodBowl;

impl Prop for FoodBowl {
    fn id(&self) -> PropID {
        PropID::FOOD_BOWL
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        // Only while the meal is really playing: anything that ends the activity (Nap Now,
        // typing) takes the bowl.
        let until = playing_until(Routine::Eat, facts, t)?;
        Some(min(
            1.0,
            max(0.0, (until - t) / Activity::eat_meal().duration),
        ))
    }
}

/// Puffs of litter rising from behind the keyboard while the cat is out of sight in its litter
/// box; its fill is the seconds since the trip began (the puffs follow the clip's scratching).
#[derive(Clone, Copy, Debug)]
pub struct LitterPuffs;

impl Prop for LitterPuffs {
    fn id(&self) -> PropID {
        PropID::LITTER_PUFFS
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        let until = playing_until(Routine::Litter, facts, t)?;
        Some(Activity::litter_trip().duration - (until - t))
    }
}

/// The paper clip on the keyboard's top edge while the cat plays with it; its fill is the seconds
/// since the play began (it wobbles at each bat, then slides off and falls behind the keyboard).
#[derive(Clone, Copy, Debug)]
pub struct PaperClip;

impl Prop for PaperClip {
    fn id(&self) -> PropID {
        PropID::PAPER_CLIP
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        let until = playing_until(Routine::PaperClip, facts, t)?;
        Some(Activity::bat_paper_clip().duration - (until - t))
    }
}
