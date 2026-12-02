//! `Animation/Layers/PropsLayer.swift`. Only `PropPose` so far (`Pose` holds it); the layer arrives in Task 6.

use crate::behavior::props::PropID;

/// How a prop looks this frame.
#[derive(Clone, PartialEq, Debug)]
pub struct PropPose {
    pub id: PropID,
    pub fill: f64,
    /// 0 ... 1, with a little overshoot as it pops in.
    pub shown: f64,
    /// Canvas units downward (slides behind the keyboard).
    pub drop: f64,
    /// The cat holds a piece of it in a paw (drawn by the prop's paw parts).
    pub holding: bool,
    /// 0 ... 1 while the prop goes away.
    pub leaving: f64,
    /// The animation time, for props that move by themselves (steam, lights, snow).
    pub clock: f64,
    /// Which look the drawing shows (`Prop.variant`).
    pub variant: i64,
}

impl PropPose {
    /// Swift's initializer with `holding: false, leaving: 0, clock: 0, variant: 0` defaulted.
    pub fn new(id: PropID, fill: f64, shown: f64, drop: f64) -> PropPose {
        PropPose {
            id,
            fill,
            shown,
            drop,
            holding: false,
            leaving: 0.0,
            clock: 0.0,
            variant: 0,
        }
    }
}
