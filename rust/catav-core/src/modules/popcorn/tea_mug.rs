//! `Modules/Popcorn/TeaMug.swift`: the prop's logic (`TeaMugDrawing` is phase 2, except the two
//! points `TeaTests` measures the held mug by).

use super::popcorn_fact::{Popcorn, Snack};
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};
use crate::geom::Point;

impl PropID {
    pub const TEA_MUG: PropID = PropID::new("teaMug");
}

/// The winter tea mug: shown instead of the popcorn bucket when the session's snack is tea.
#[derive(Clone, Copy, Debug)]
pub struct TeaMug;

impl TeaMug {
    /// The mug's center x on the desk (`TeaMugDrawing.cx`).
    pub const CX: f64 = 45.0;
    /// Where the paw grips the mug: the sip clip's reach point (`TeaMugDrawing.grip`).
    pub const GRIP: Point = Point { x: 53.0, y: 98.0 };
}

impl Prop for TeaMug {
    fn id(&self) -> PropID {
        PropID::TEA_MUG
    }

    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64> {
        let p = facts.fact::<Popcorn>();
        if p.settled(t) && p.snack == Snack::Tea {
            Some(p.fill())
        } else {
            None
        }
    }
}
