#![allow(dead_code)]
//! Test code shared by several test files (Swift declares these at test-module level).

pub mod events;
pub mod scenarios;
pub mod test_cat;
pub mod trace;

use catav_core::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use catav_core::animation::clips::{Clip, ClipKey, ClipSpec};
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::modes::mode_tree::ResolvedMode;
use catav_core::behavior::modes::strategies::Condition;
use catav_core::behavior::modes::r#trait::Trait;

/// `ModeTreeTests.swift`'s `TestAlways`.
pub struct TestAlways;

impl Condition for TestAlways {
    fn holds(&self, _facts: &BrainFacts, _t: f64) -> bool {
        true
    }
}

/// `ModeTreeTests.swift`'s `TestNever`.
pub struct TestNever;

impl Condition for TestNever {
    fn holds(&self, _facts: &BrainFacts, _t: f64) -> bool {
        false
    }
}

/// `CatalogTests.swift`'s `stubClip`.
pub fn stub_clip(name: &'static str) -> ClipSpec {
    ClipSpec::new(name, false, |_| {
        Clip::new(1.0, vec![ClipKey::new(0.0, &[]), ClipKey::new(1.0, &[])])
    })
}

/// `ExtensibilityTests.swift`'s `PointerInRightEdge`: the pointer is near the canvas's right edge.
pub struct PointerInRightEdge;

impl Condition for PointerInRightEdge {
    fn holds(&self, f: &BrainFacts, _t: f64) -> bool {
        f.last_pointer.map(|p| p.x).unwrap_or(0.0) > 180.0
    }
}

/// `ExtensibilityTests.swift`'s `HeadDip`: how far the head dips in a mode.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct HeadDip {
    pub amount: f64,
}

impl Trait for HeadDip {
    fn standard() -> HeadDip {
        HeadDip { amount: 0.0 }
    }
}

/// `ExtensibilityTests.swift`'s `HeadDipLayer`: lowers the head by the mode's `HeadDip`.
#[derive(Default)]
pub struct HeadDipLayer {
    dip: f64,
}

impl AnimationLayer for HeadDipLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.dip = mode.get::<HeadDip>().amount;
    }

    fn apply(&mut self, frame: &mut AnimationFrame, _ctx: &mut AnimationContext) {
        frame.pose.head_offset.dy += self.dip;
    }
}

/// Whether a strategy (or any trait object with an `Any` supertrait) is a `T`: Swift's `is`.
pub fn is<T: 'static>(value: &dyn std::any::Any) -> bool {
    value.is::<T>()
}

/// The standard catalog's activity named `name` (Swift's `Activity.<name>`), for activities whose
/// module hasn't been ported yet; panics while it's missing.
pub fn standard_activity(name: &str) -> Activity {
    BehaviorCatalog::standard()
        .activities()
        .iter()
        .find(|a| a.name == name)
        .cloned()
        .unwrap_or_else(|| panic!("no activity {name} in the standard catalog"))
}
