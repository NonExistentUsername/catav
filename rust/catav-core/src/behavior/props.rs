//! The logic of props. Their drawing (`PropScene`, `PropAnchor`, `SceneLight`,
//! `KeyboardLighting` and `makeDrawing`) belongs to the shells.

use super::modes::brain_facts::BrainFacts;
use std::fmt;

/// Names an object the cat can have beside it or on it (a popcorn bucket, headphones, ...).
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct PropID(&'static str);

impl PropID {
    pub const fn new(name: &'static str) -> PropID {
        PropID(name)
    }

    pub fn name(&self) -> &'static str {
        self.0
    }
}

impl fmt::Display for PropID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// A prop the brain says is present this tick, with how full it is (0 empty … 1 full) and which
/// look it shows (`Prop::variant`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PropState {
    pub id: PropID,
    pub fill: f64,
    pub variant: i64,
}

impl PropState {
    /// The constructor with `variant: 0` defaulted.
    pub fn new(id: PropID, fill: f64) -> PropState {
        PropState {
            id,
            fill,
            variant: 0,
        }
    }
}

/// An object the cat can have: when it's there (from the facts). Its drawing is a `PropArt` in catav-draw.
pub trait Prop: Send + Sync {
    fn id(&self) -> PropID;
    /// When it's shown, how full it is (0 empty … 1 full); `None` = not shown. Pure: reads facts
    /// only. The brain reports it under `id`.
    fn state(&self, facts: &BrainFacts, t: f64) -> Option<f64>;
    /// Which look the drawing shows (a color set, a light mode …): the module defines the numbers.
    /// Read only while the prop is shown.
    fn variant(&self, _facts: &BrainFacts, _t: f64) -> i64 {
        0
    }
}
