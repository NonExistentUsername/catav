//! `CatKitTests/PropsTests.swift`: the props' logic. The test props' drawings (`BoxDrawing`,
//! `RigDrawing`, …) and the tests that check `CatRenderer` or a drawing are phase 2; the props
//! themselves are all kept, so the catalog is Swift's.

mod support;

use catav_core::animation::animation_layer::LayerSpec;
use catav_core::animation::cat_animator::CatAnimator;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, BrainOutput, CatBrain, Gaze};
use catav_core::behavior::modes::brain_facts::{BrainFacts, Fact};
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::props::{Prop, PropID, PropState};
use catav_core::behavior::senses::projection::Projection;
use catav_core::behavior::senses::stimulus::Stimulus;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use std::sync::Arc;
use support::test_cat::TestCat;

// Test-only prop: a box shown while a module fact says so.
const TEST_BOX: PropID = PropID::new("testBox");

#[derive(Clone, Default)]
struct BoxWanted {
    on: bool,
}

impl Fact for BoxWanted {
    fn initial() -> BoxWanted {
        BoxWanted::default()
    }
}

#[derive(Debug)]
struct WantBox {
    on: bool,
}

impl Stimulus for WantBox {}

#[derive(Clone)]
struct BoxProjection;

impl Projection for BoxProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, _t: f64) {
        if let Some(s) = stimulus.get::<WantBox>() {
            facts.set_fact(BoxWanted { on: s.on });
        }
    }
}

struct TestBox;

impl Prop for TestBox {
    fn id(&self) -> PropID {
        TEST_BOX
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        if facts.fact::<BoxWanted>().on {
            Some(1.0)
        } else {
            None
        }
    }
}

// Test-only prop copied from `TestBox`, shown at the same time; it must still be reported as itself.
const TEST_BOX_COPY: PropID = PropID::new("testBoxCopy");

struct BoxCopy;

impl Prop for BoxCopy {
    fn id(&self) -> PropID {
        TEST_BOX_COPY
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        if facts.fact::<BoxWanted>().on {
            Some(0.5)
        } else {
            None
        }
    }
}

/// A prop the brain never shows on its own (Swift's `Rig`, `Depths` and `NeckProp`, which only
/// test their drawings).
struct NeverShown(PropID);

impl Prop for NeverShown {
    fn id(&self) -> PropID {
        self.0
    }

    fn state(&self, _facts: &BrainFacts, _t: f64) -> Option<f64> {
        None
    }
}

// Test-only prop that shows in look 7 once asked.
const TEST_SCENE: PropID = PropID::new("testScene");

#[derive(Clone, Default)]
struct SceneWanted {
    on: bool,
}

impl Fact for SceneWanted {
    fn initial() -> SceneWanted {
        SceneWanted::default()
    }
}

#[derive(Debug)]
struct WantScene;

impl Stimulus for WantScene {}

#[derive(Clone)]
struct SceneProjection;

impl Projection for SceneProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, _t: f64) {
        if stimulus.get::<WantScene>().is_some() {
            facts.set_fact(SceneWanted { on: true });
        }
    }
}

struct SceneProp;

impl Prop for SceneProp {
    fn id(&self) -> PropID {
        TEST_SCENE
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        if facts.fact::<SceneWanted>().on {
            Some(1.0)
        } else {
            None
        }
    }

    fn variant(&self, _facts: &BrainFacts, _t: f64) -> i64 {
        7
    }
}

fn box_catalog() -> BehaviorCatalog {
    BehaviorCatalog::standard()
        .adding_projection(BoxProjection)
        .adding_prop(TestBox)
        .adding_prop(NeverShown(PropID::new("testRig")))
        .adding_prop(NeverShown(PropID::new("testDepths")))
        .adding_projection(SceneProjection)
        .adding_prop(SceneProp)
        .adding_prop(NeverShown(PropID::new("testNeck")))
}

fn output(props: Vec<PropState>) -> BrainOutput {
    BrainOutput {
        mode: Mode::IDLE,
        started_activity: None,
        gestures: vec![],
        paw_commands: vec![],
        gaze: Gaze::None,
        in_zone: false,
        purring: false,
        decisions: vec![],
        props,
    }
}

fn brain(catalog: BehaviorCatalog) -> CatBrain {
    CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        BrainConfig::new(),
        42,
        0.0,
        Arc::new(catalog),
    )
}

#[test]
fn props_feed_brain_output() {
    let mut brain = brain(box_catalog());
    assert!(brain.tick(0.0).props.is_empty());
    brain.receive(&WantBox { on: true }, 0.1);
    assert_eq!(brain.tick(0.2).props, [PropState::new(TEST_BOX, 1.0)]);
}

/// The brain reports each prop under its own id, so one prop can't draw as another.
#[test]
fn each_prop_is_reported_under_its_own_id() {
    let mut brain = brain(box_catalog().adding_prop(BoxCopy));
    brain.receive(&WantBox { on: true }, 0.1);
    assert_eq!(
        brain.tick(0.2).props,
        [
            PropState::new(TEST_BOX, 1.0),
            PropState::new(TEST_BOX_COPY, 0.5)
        ]
    );
}

#[test]
fn props_leave_with_progress() {
    let mut a = CatAnimator::new(
        CatLayout::standard(),
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        Arc::new(box_catalog()),
    );
    let mut poses: Vec<(f64, Option<PropPose>)> = vec![];
    for k in 0..=60 {
        let t = (k as f64) / 40.0;
        let props = if t < 1.0 {
            vec![PropState::new(TEST_BOX, 0.5)]
        } else {
            vec![]
        };
        let pose = a.step(&output(props), 1.0 / 40.0, t);
        poses.push((t, pose.props.iter().find(|p| p.id == TEST_BOX).cloned()));
    }
    let at = |t: f64| {
        poses
            .iter()
            .min_by(|a, b| {
                (a.0 - t)
                    .abs()
                    .partial_cmp(&(b.0 - t).abs())
                    .expect("numbers")
            })
            .expect("poses")
            .1
            .clone()
    };
    assert!(at(0.0).map(|p| p.shown).unwrap_or(1.0) < 0.2);
    assert!((at(0.3).map(|p| p.shown).unwrap_or(0.0) - 1.0).abs() < 0.05);
    let leaving: Vec<PropPose> = poses
        .iter()
        .filter(|p| p.0 > 1.0)
        .filter_map(|p| p.1.clone())
        .collect();
    // Swift's `(leaving.map(\.leaving).max() ?? 0) > 0.9`.
    assert!(leaving.iter().any(|p| p.leaving > 0.9));
    assert!(leaving.iter().all(|p| p.drop == 0.0)); // each drawing leaves its own way
    assert!(
        poses
            .iter()
            .filter(|p| p.0 > 1.0)
            .all(|p| p.1.as_ref().map(|p| p.fill).unwrap_or(0.5) == 0.5)
    ); // keeps its fill as it leaves
    assert!(at(1.4).is_none());
}

#[test]
fn duplicate_prop_ids_are_rejected() {
    let s = BehaviorCatalog::standard();
    let clips: Vec<_> = s.clips().values().cloned().collect();
    let props: Vec<Arc<dyn Prop>> = vec![Arc::new(TestBox), Arc::new(TestBox)];
    let problems = BehaviorCatalog::problems(
        Some(s.modes()),
        s.activities(),
        &clips,
        &LayerSpec::standard(),
        s.reactions(),
        &props,
    );
    assert_eq!(problems, ["duplicate prop testBox"]);
}

#[test]
fn variant_reaches_the_drawing() {
    let mut cat = TestCat::with(Arc::new(box_catalog()), BrainConfig::new(), 30.0, false);
    cat.send(WantScene, 0.5);
    cat.run(1.0);
    let pose = cat
        .frames()
        .last()
        .expect("frames")
        .pose
        .props
        .iter()
        .find(|p| p.id == TEST_SCENE)
        .cloned();
    assert_eq!(pose.map(|p| p.variant), Some(7));
}
