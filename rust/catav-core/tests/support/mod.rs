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
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::brain_facts::{BrainFacts, Fact};
use catav_core::behavior::modes::mode_tree::ResolvedMode;
use catav_core::behavior::modes::priority::Priority;
use catav_core::behavior::modes::strategies::Condition;
use catav_core::behavior::modes::r#trait::Trait;
use catav_core::behavior::reactions::reaction_rule::ReactionRule;
use catav_core::behavior::senses::projection::Projection;
use catav_core::behavior::senses::stimulus::Stimulus;
use std::sync::Arc;
use test_cat::{Frame, TestCat};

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

/// `AttentionBudgetTests.swift`'s `NudgeEveryTick`: asks for a gesture on every tick, at a chosen
/// priority.
pub struct NudgeEveryTick {
    pub priority: Priority,
}

impl NudgeEveryTick {
    pub fn new(priority: Priority) -> NudgeEveryTick {
        NudgeEveryTick { priority }
    }

    pub fn nudge(&self) -> Gesture {
        Gesture::new("nudge", Activity::ear_twitch().clip_spec).with_priority(self.priority)
    }
}

impl ReactionRule for NudgeEveryTick {
    fn gestures(&self) -> Vec<Gesture> {
        vec![self.nudge()]
    }

    fn tick(&self, _facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        Some(self.nudge())
    }
}

/// `AttentionBudgetTests.swift`'s `nudgingCat`: the standard cat plus `NudgeEveryTick`. (Swift's
/// `tracing:` parameter never reached the cat, so it is left out.)
pub fn nudging_cat(priority: Priority) -> TestCat {
    let catalog =
        BehaviorCatalog::standard().adding_reaction(NudgeEveryTick::new(priority), vec![]);
    TestCat::with(Arc::new(catalog), BrainConfig::new(), 30.0, false)
}

/// The frame nearest `t` (the first of two as near): the Swift suites' private `frame(_:at:)`.
pub fn frame_at(cat: &TestCat, t: f64) -> &Frame {
    cat.frames()
        .iter()
        .min_by(|a, b| {
            (a.t - t)
                .abs()
                .partial_cmp(&(b.t - t).abs())
                .expect("frame times are numbers")
        })
        .expect("the cat has run")
}

/// `StimulusTests.swift`'s `SeenStimuli`: a module fact, the type names of the stimuli a test
/// projection saw, in order.
#[derive(Clone)]
pub struct SeenStimuli {
    pub names: Vec<String>,
}

impl Fact for SeenStimuli {
    fn initial() -> SeenStimuli {
        SeenStimuli { names: vec![] }
    }
}

/// Swift's `String(describing: type(of: stimulus))`: the type name that leads the stimulus's `Debug`.
pub fn type_name(s: &dyn Stimulus) -> String {
    let debug = format!("{s:?}");
    debug
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .next()
        .unwrap_or_default()
        .to_string()
}

/// `StimulusTests.swift`'s `RecordingProjection`: records every stimulus in `SeenStimuli`.
#[derive(Clone)]
pub struct RecordingProjection;

impl Projection for RecordingProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, _t: f64) {
        let mut seen = facts.fact::<SeenStimuli>();
        seen.names.push(type_name(stimulus));
        facts.set_fact(seen);
    }
}
