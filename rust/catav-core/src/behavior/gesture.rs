//! `Behavior/Gesture.swift`.

use super::modes::priority::Priority;
use crate::animation::clips::{ClipID, ClipSpec};
use std::fmt;
use std::hash::{Hash, Hasher};

/// A short, one-off animation the cat plays in response to something (a startle, a nod at Return …).
/// Each one is a single declaration, in the folder of the module that registers it: its name and
/// its clip together.
#[derive(Clone)]
pub struct Gesture {
    pub name: &'static str,
    /// Its clip's id.
    pub clip: ClipID,
    pub clip_spec: ClipSpec,
    /// How much the gesture matters. A rule's gestures in the ambient band (`AMBIENT` ± 50) or below
    /// are rate-limited by the attention budget, so the cat never gets needy.
    pub priority: Priority,
}

impl Gesture {
    /// Swift's initializer with `priority: .work` defaulted (see `with_priority`).
    pub fn new(name: &'static str, clip: ClipSpec) -> Gesture {
        Gesture {
            name,
            clip: clip.id,
            clip_spec: clip,
            priority: Priority::WORK,
        }
    }

    pub fn with_priority(mut self, priority: Priority) -> Gesture {
        self.priority = priority;
        self
    }
}

impl PartialEq for Gesture {
    fn eq(&self, b: &Gesture) -> bool {
        self.name == b.name && self.clip == b.clip && self.priority == b.priority
    }
}

impl Eq for Gesture {}

impl Hash for Gesture {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.name.hash(state);
        self.clip.hash(state);
        self.priority.hash(state);
    }
}

impl fmt::Display for Gesture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

/// `Gesture(name)`: a gesture is known by its name.
impl fmt::Debug for Gesture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Gesture({})", self.name)
    }
}
