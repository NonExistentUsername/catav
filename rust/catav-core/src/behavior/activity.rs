//! `Behavior/Activity.swift`.

use crate::animation::clips::{ClipID, ClipSpec};
use std::fmt;

/// Something the cat does by itself while resting (grooming, a yawn, a stretch …) or on request.
/// Each one is a single declaration, in the folder of the module that registers it: its numbers and
/// its clip together.
#[derive(Clone)]
pub struct Activity {
    pub name: &'static str,
    /// How long it occupies the cat, in seconds: its clip's duration.
    pub duration: f64,
    /// Relative chance of being picked; `sleepy_weight` applies when drowsy or at bedtime.
    /// Zero means it only plays on request.
    pub weight: f64,
    pub sleepy_weight: f64,
    /// Playing it counts as the person being active, so a sleeping cat wakes for it.
    pub wakes: bool,
    /// Its clip's id.
    pub clip: ClipID,
    pub clip_spec: ClipSpec,
}

impl Activity {
    /// Swift's initializer with `wakes: true` defaulted (see `with_wakes`).
    pub fn new(name: &'static str, weight: f64, sleepy_weight: f64, clip: ClipSpec) -> Activity {
        Activity {
            name,
            duration: clip.clip().duration,
            weight,
            sleepy_weight,
            wakes: true,
            clip: clip.id,
            clip_spec: clip,
        }
    }

    pub fn with_wakes(mut self, wakes: bool) -> Activity {
        self.wakes = wakes;
        self
    }
}

impl PartialEq for Activity {
    fn eq(&self, b: &Activity) -> bool {
        self.name == b.name
            && self.duration == b.duration
            && self.weight == b.weight
            && self.sleepy_weight == b.sleepy_weight
            && self.wakes == b.wakes
    }
}

impl fmt::Display for Activity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

/// `Activity(name)`: an activity is known by its name (and holds no typed text).
impl fmt::Debug for Activity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Activity({})", self.name)
    }
}
