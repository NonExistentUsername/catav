//! `CatKitTests/DecisionTraceTests.swift`.

mod support;

use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::decision::{Decision, HoldReason};
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_tree::{Entry, ModeSpec};
use catav_core::behavior::modes::priority::Priority;
use catav_core::behavior::modes::strategies::When;
use std::sync::Arc;
use support::NudgeEveryTick;
use support::test_cat::TestCat;

fn tracing_cat(catalog: Arc<BehaviorCatalog>) -> TestCat {
    TestCat::with(catalog, BrainConfig::new(), 30.0, true)
}

#[test]
fn trace_explains_mode_changes() {
    let mut cat = tracing_cat(BehaviorCatalog::standard());
    cat.r#type("hi", 0.5, 0.12);
    let frames = cat.run(3.0);
    let mut previous = Mode::IDLE;
    for f in &frames {
        let changes: Vec<(Mode, Mode)> = f
            .output
            .decisions
            .iter()
            .filter_map(|d| match d {
                Decision::ModeChanged { from, to, .. } => Some((*from, *to)),
                _ => None,
            })
            .collect();
        if f.output.mode != previous {
            assert_eq!(changes.len(), 1, "t={}", f.t);
            assert!(
                changes.first() == Some(&(previous, f.output.mode)),
                "t={}",
                f.t
            );
        } else {
            assert!(changes.is_empty(), "t={}", f.t);
        }
        previous = f.output.mode;
    }
    let to_typing = frames
        .iter()
        .flat_map(|f| f.output.decisions.iter())
        .find(|d| {
            matches!(
                d,
                Decision::ModeChanged {
                    from: Mode::IDLE,
                    to: Mode::TYPING,
                    ..
                }
            )
        });
    assert_eq!(
        to_typing,
        Some(&Decision::ModeChanged {
            from: Mode::IDLE,
            to: Mode::TYPING,
            priority: Priority::WORK,
            condition: "KeyedRecently"
        })
    );
}

#[test]
fn one_line_conditions_name_the_trace() {
    let nook = Mode::new("nook");
    let tree = BehaviorCatalog::standard().modes().adding(
        ModeSpec::new(nook)
            .with_parent(Mode::AWAKE)
            .with_entries(vec![Entry::new(
                When::new("Always", |_, _| true),
                Priority::AMBIENT - 50,
            )]),
    );
    let mut cat = tracing_cat(Arc::new(BehaviorCatalog::standard().with_modes(tree)));
    let decisions: Vec<String> = cat
        .run(1.0)
        .iter()
        .flat_map(|f| f.output.decisions.iter().map(|d| d.to_string()))
        .collect();
    assert!(decisions.contains(&"mode idle → nook (250 Always)".to_string()));
}

#[test]
fn trace_is_empty_when_off() {
    let mut cat = TestCat::new();
    cat.r#type("hi", 0.5, 0.12);
    assert!(cat.run(3.0).iter().all(|f| f.output.decisions.is_empty()));
}

#[test]
fn trace_shows_held_back_gestures() {
    let mut cat = tracing_cat(Arc::new(
        BehaviorCatalog::standard().adding_reaction(NudgeEveryTick::new(Priority::AMBIENT), vec![]),
    ));
    let decisions: Vec<Decision> = cat
        .run(1.0)
        .iter()
        .flat_map(|f| f.output.decisions.iter().cloned())
        .collect();
    let nudge = NudgeEveryTick::new(Priority::AMBIENT).nudge();
    let played = Decision::GesturePlayed {
        gesture: nudge.clone(),
        by: "NudgeEveryTick",
    };
    assert_eq!(decisions.iter().filter(|d| **d == played).count(), 3);
    assert!(decisions.contains(&Decision::GestureHeldBack {
        gesture: nudge,
        by: "NudgeEveryTick",
        reason: HoldReason::Budget
    }));
}

#[test]
fn trace_shows_activities() {
    let mut idle = tracing_cat(BehaviorCatalog::standard());
    let spontaneous: Vec<Decision> = idle
        .run(5.0)
        .iter()
        .flat_map(|f| f.output.decisions.iter().cloned())
        .collect();
    assert!(spontaneous.iter().any(|d| matches!(
        d,
        Decision::ActivityStarted {
            requested: false,
            ..
        }
    )));
    let mut asked = tracing_cat(BehaviorCatalog::standard());
    asked.play(&Activity::wave(), 1.0);
    assert!(
        asked
            .run(2.0)
            .iter()
            .flat_map(|f| f.output.decisions.iter())
            .any(|d| *d
                == Decision::ActivityStarted {
                    activity: Activity::wave(),
                    requested: true
                })
    );
}
