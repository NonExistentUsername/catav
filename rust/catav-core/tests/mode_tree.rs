//! `CatKitTests/ModeTreeTests.swift`.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::modes::common_strategies::{LookAtUser, PausedActivities};
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_traits::{StatusText, UsesActivities, UsesGaze};
use catav_core::behavior::modes::mode_tree::{Entry, ModeSpec, ModeTree, Transition};
use catav_core::behavior::modes::priority::Priority;
use catav_core::behavior::modes::strategies::{FrameRatePreference, When};
use std::collections::BTreeSet;
use support::{TestAlways, TestNever, is};

fn specs() -> Vec<ModeSpec> {
    vec![
        ModeSpec::new(Mode::CAT).with_traits(vec![
            UsesActivities::new(PausedActivities).into(),
            StatusText::new("root").into(),
        ]),
        ModeSpec::new(Mode::AWAKE)
            .with_parent(Mode::CAT)
            .with_traits(vec![UsesGaze::new(LookAtUser).into()]),
        ModeSpec::new(Mode::TYPING)
            .with_parent(Mode::AWAKE)
            .with_traits(vec![FrameRatePreference::ACTIVE.into()]),
        ModeSpec::new(Mode::IDLE).with_parent(Mode::AWAKE),
    ]
}

fn tree_with(transitions: Vec<Transition>) -> ModeTree {
    ModeTree::new(specs(), transitions)
}

fn tree() -> ModeTree {
    tree_with(vec![Transition::new(
        Mode::IDLE,
        TestAlways,
        Priority::FALLBACK,
    )])
}

fn facts() -> BrainFacts {
    BrainFacts::new(BrainConfig::new(), 0.0)
}

fn plus(mut specs: Vec<ModeSpec>, spec: ModeSpec) -> Vec<ModeSpec> {
    specs.push(spec);
    specs
}

#[test]
fn resolution_inherits_from_ancestors() {
    let t = tree();
    assert_eq!(
        t.resolved(Mode::TYPING).get::<FrameRatePreference>(),
        FrameRatePreference::ACTIVE
    );
    assert_eq!(
        t.resolved(Mode::IDLE).get::<FrameRatePreference>(),
        FrameRatePreference::CALM
    );
    assert!(is::<LookAtUser>(
        &*t.resolved(Mode::IDLE).get::<UsesGaze>().strategy
    ));
    assert_eq!(
        t.resolved(Mode::IDLE).path,
        vec![Mode::IDLE, Mode::AWAKE, Mode::CAT]
    );
    assert_eq!(t.resolved(Mode::IDLE).get::<StatusText>().text, "root");
}

#[test]
fn is_in_follows_the_tree() {
    let t = tree();
    assert!(
        t.is_in(Mode::TYPING, Mode::AWAKE)
            && t.is_in(Mode::TYPING, Mode::CAT)
            && t.is_in(Mode::TYPING, Mode::TYPING)
    );
    assert!(!t.is_in(Mode::AWAKE, Mode::TYPING) && !t.is_in(Mode::IDLE, Mode::TYPING));
}

#[test]
fn a_mode_carries_its_entries() {
    let nook = Mode::new("nook");
    let spec = ModeSpec::new(nook)
        .with_parent(Mode::AWAKE)
        .with_entries(vec![Entry::new(
            When::new("Always", |_, _| true),
            Priority::AMBIENT - 50,
        )]);
    let t = ModeTree::new(
        plus(specs(), spec),
        vec![Transition::new(Mode::IDLE, TestAlways, Priority::FALLBACK)],
    );
    let entry = t.transitions().iter().find(|x| x.to == nook);
    assert_eq!(entry.map(|e| e.priority), Some(Priority::AMBIENT - 50));
    assert_eq!(
        entry.map(|e| e.from.clone()),
        Some(BTreeSet::from([Mode::CAT]))
    );
    assert_eq!(t.transitions().len(), 2);
    assert_eq!(
        t.adding_transition(Transition::new(Mode::TYPING, TestNever, Priority::WORK))
            .transitions()
            .len(),
        3
    );
}

#[test]
fn select_takes_first_matching_transition() {
    let t = tree_with(vec![
        Transition::new(Mode::IDLE, TestAlways, Priority::WORK).with_from(&[Mode::TYPING]),
        Transition::new(Mode::TYPING, TestAlways, Priority::FALLBACK),
    ]);
    let f = facts();
    assert_eq!(t.select(Mode::TYPING, &f, 1.0), Mode::IDLE);
    assert_eq!(t.select(Mode::IDLE, &f, 1.0), Mode::TYPING);
}

#[test]
fn select_skips_transitions_whose_from_excludes_current_or_ancestors() {
    let t = tree_with(vec![
        Transition::new(Mode::TYPING, TestAlways, Priority::WORK).with_from(&[Mode::TYPING]),
        Transition::new(Mode::IDLE, TestAlways, Priority::FALLBACK).with_from(&[Mode::AWAKE]),
    ]);
    let f = facts();
    assert_eq!(t.select(Mode::IDLE, &f, 1.0), Mode::IDLE);
    let none = tree_with(vec![
        Transition::new(Mode::TYPING, TestAlways, Priority::WORK).with_from(&[Mode::TYPING]),
    ]);
    assert_eq!(none.select(Mode::IDLE, &f, 1.0), Mode::IDLE); // nothing applies: stay
}

#[test]
fn unknown_mode_resolves_to_root_defaults() {
    // Review Focus 4
    let t = tree();
    let r = t.resolved(Mode::new("nope"));
    assert!(r.path == vec![Mode::CAT] && r.get::<StatusText>().text == "root");
}

#[test]
fn problems_detects_malformed_trees() {
    // Review Focus 5
    let ok = || vec![Transition::new(Mode::IDLE, TestAlways, Priority::FALLBACK)];
    assert!(ModeTree::problems(&specs(), &ok()).is_empty());
    assert!(
        !ModeTree::problems(
            &plus(specs(), ModeSpec::new(Mode::IDLE).with_parent(Mode::AWAKE)),
            &ok()
        )
        .is_empty()
    );
    assert!(
        !ModeTree::problems(
            &plus(
                specs(),
                ModeSpec::new(Mode::PETTING).with_parent(Mode::RESTING)
            ),
            &ok()
        )
        .is_empty()
    );
    assert!(
        !ModeTree::problems(
            &specs(),
            &[Transition::new(Mode::AWAKE, TestAlways, Priority::FALLBACK)]
        )
        .is_empty()
    );
    assert!(
        !ModeTree::problems(
            &plus(specs(), ModeSpec::new(Mode::new("second root"))),
            &ok()
        )
        .is_empty()
    );
    assert!(
        !ModeTree::problems(
            &specs(),
            &[Transition::new(Mode::IDLE, TestAlways, Priority::FALLBACK)
                .with_from(&[Mode::new("ghost")])]
        )
        .is_empty()
    );
}

#[test]
fn adding_and_inserting_extend_the_tree() {
    let corner = Mode::new("corner");
    let base = tree();
    let extended = base
        .adding(
            ModeSpec::new(corner)
                .with_parent(Mode::AWAKE)
                .with_traits(vec![StatusText::new("corner").into()]),
        )
        .adding_transition(Transition::new(corner, TestAlways, Priority::PHYSICAL + 50));
    let f = facts();
    assert_eq!(extended.select(Mode::IDLE, &f, 1.0), corner);
    assert_eq!(extended.resolved(corner).get::<StatusText>().text, "corner");
    assert_eq!(base.select(Mode::IDLE, &f, 1.0), Mode::IDLE);
    assert_eq!(base.resolved(corner).path, vec![Mode::CAT]);
}

// MARK: Priorities

#[test]
fn priorities_decide_not_registration_order() {
    let t = tree_with(vec![
        Transition::new(Mode::IDLE, TestAlways, Priority::FALLBACK),
        Transition::new(Mode::TYPING, TestAlways, Priority::WORK),
    ]);
    assert_eq!(t.select(Mode::IDLE, &facts(), 1.0), Mode::TYPING);
    assert_eq!(
        t.transitions().iter().map(|x| x.to).collect::<Vec<_>>(),
        vec![Mode::TYPING, Mode::IDLE]
    );
}

#[test]
fn equal_priorities_are_a_problem() {
    let problems = ModeTree::problems(
        &specs(),
        &[
            Transition::new(Mode::IDLE, TestAlways, Priority::WORK),
            Transition::new(Mode::TYPING, TestAlways, Priority::WORK),
        ],
    );
    assert!(!problems.is_empty());
    assert!(
        problems
            .iter()
            .any(|p| p.contains("500") && p.contains("idle") && p.contains("typing"))
    );
}

#[test]
fn command_ties_are_rejected() {
    let problems = ModeTree::problems(
        &specs(),
        &[
            Transition::new(Mode::IDLE, TestAlways, Priority::COMMAND),
            Transition::new(Mode::TYPING, TestAlways, Priority::COMMAND),
        ],
    );
    assert!(problems.iter().any(|p| p.contains("share priority")));
}

/// A transition that sorts into the middle with a narrow `from` must not shift which rows apply.
#[test]
fn applicable_indexes_follow_the_sorted_table() {
    let t = tree_with(vec![
        Transition::new(Mode::IDLE, TestAlways, Priority::FALLBACK).with_from(&[Mode::TYPING]),
        Transition::new(Mode::TYPING, TestAlways, Priority::WORK),
    ]);
    assert_eq!(t.select(Mode::IDLE, &facts(), 1.0), Mode::TYPING);
}

#[test]
#[ignore = "needs sleep, petting, breakReminders, dozing, popcorn, routines, newYear, battery, music (Task 10)"]
fn adding_a_transition_slots_in_by_priority() {
    const BATTERY_FLAT: Mode = Mode::new("batteryFlat"); // Mode::BATTERY_FLAT (Task 10)
    let t = BehaviorCatalog::standard()
        .modes()
        .adding_transition(Transition::new(
            Mode::TYPING,
            TestNever,
            Priority::AMBIENT + 50,
        ));
    assert_eq!(t.transitions().len(), 19);
    assert_eq!(t.transitions()[12].priority, Priority::AMBIENT + 50);
    assert!(t.transitions()[11].to == Mode::ASLEEP && t.transitions()[13].to == BATTERY_FLAT);
}
