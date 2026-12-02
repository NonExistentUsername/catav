//! `Modules/Popcorn/PopcornBucket.swift`: the prop's logic (`PopcornBucketDrawing` is phase 2,
//! except its `stage`, a pure helper `PopcornTests` checks).

use super::popcorn_fact::{Popcorn, Snack};
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const POPCORN_BUCKET: PropID = PropID::new("popcornBucket");
}

/// The bucket is beside the keyboard for the whole viewing session, whatever the cat is doing;
/// during a bite a kernel rides in the left paw.
#[derive(Clone, Copy, Debug)]
pub struct PopcornBucket;

impl PopcornBucket {
    /// The heap the drawing shows: full above 70 %, half above 20 %, else nearly empty
    /// (`PopcornBucketDrawing.stage`).
    pub fn stage(fill: f64) -> i64 {
        if fill > 0.7 {
            0
        } else if fill > 0.2 {
            1
        } else {
            2
        }
    }
}

impl Prop for PopcornBucket {
    fn id(&self) -> PropID {
        PropID::POPCORN_BUCKET
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        let p = facts.fact::<Popcorn>();
        if p.settled(t) && p.snack == Snack::Popcorn {
            Some(p.fill())
        } else {
            None
        }
    }
}
