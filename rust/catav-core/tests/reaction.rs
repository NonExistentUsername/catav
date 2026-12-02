//! `CatKitTests/ReactionTests.swift`.

mod support;

use catav_core::animation::animation_layer::LayerSpec;
use catav_core::animation::clips::ClipSpec;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, CatBrain};
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_traits::UsesLifecycle;
use catav_core::behavior::modes::mode_tree::ModeSpec;
use catav_core::behavior::modes::strategies::ModeLifecycle;
use catav_core::behavior::reactions::reaction_rule::ReactionRule;
use catav_core::behavior::senses::stimulus::{BedtimeChanged, KeyInput, Stimulus};
use catav_core::input::key_event::KeyEventKind;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use std::sync::Arc;
use support::stub_clip;

/// Test-only: startles as bedtime begins (the facts still show the old bedtime).
struct StartleAtBedtime;

impl ReactionRule for StartleAtBedtime {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Gesture::startle()]
    }

    fn react(&self, stimulus: &dyn Stimulus, facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        let bedtime = stimulus.get::<BedtimeChanged>()?;
        if !bedtime.on || facts.bedtime {
            return None;
        }
        Some(Gesture::startle())
    }
}

fn ghost() -> Gesture {
    Gesture::new("ghost", stub_clip("ghost"))
}

/// Test-only: declares a gesture whose clip no catalog has.
struct GhostRule;

impl ReactionRule for GhostRule {
    fn gestures(&self) -> Vec<Gesture> {
        vec![ghost()]
    }
}

/// Test-only: a lifecycle that can play a gesture whose clip no catalog has.
struct GhostLifecycle;

impl ModeLifecycle for GhostLifecycle {
    fn gestures(&self) -> Vec<Gesture> {
        vec![ghost()]
    }
}

fn brain(config: BrainConfig, catalog: Arc<BehaviorCatalog>) -> CatBrain {
    CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        config,
        42,
        0.0,
        catalog,
    )
}

fn down(code: KeyCode) -> KeyInput {
    KeyInput::new(KeyEventKind::Down, code)
}

#[test]
fn return_nods_only_when_reactions_are_on() {
    for enabled in [true, false] {
        let mut c = BrainConfig::new();
        c.set_reactions_enabled(enabled);
        let mut b = brain(c, BehaviorCatalog::standard());
        b.receive(&down(KeyCode::RETURN), 1.0);
        assert_eq!(
            b.tick(1.01).gestures.contains(&Gesture::enter_tap()),
            enabled
        );
    }
}

#[test]
fn delete_spree_fires_once_per_spree() {
    let mut b = brain(BrainConfig::new(), BehaviorCatalog::standard());
    let mut gestures: Vec<Gesture> = vec![];
    for i in 0..6 {
        let t = 1.0 + (i as f64) * 0.2;
        b.receive(&down(KeyCode::DELETE), t);
        gestures.extend(b.tick(t + 0.01).gestures);
    }
    assert_eq!(
        gestures
            .iter()
            .filter(|g| **g == Gesture::ears_flat())
            .count(),
        1
    );
}

#[test]
fn a_custom_rule_plugs_in() {
    let catalog = BehaviorCatalog::standard().adding_reaction(StartleAtBedtime, vec![]);
    let mut b = brain(BrainConfig::new(), Arc::new(catalog));
    let _ = b.tick(1.0);
    b.receive(&BedtimeChanged { on: true }, 1.1);
    assert!(b.tick(1.2).gestures.contains(&Gesture::startle()));
    b.receive(&BedtimeChanged { on: true }, 1.3); // a repeated "on" is not a change
    assert!(!b.tick(1.4).gestures.contains(&Gesture::startle()));
}

#[test]
fn catalog_checks_rule_and_lifecycle_clips() {
    let std = BehaviorCatalog::standard();
    let clips: Vec<ClipSpec> = std.clips().values().cloned().collect();
    let layers = LayerSpec::standard();
    let mut with_ghost: Vec<Arc<dyn ReactionRule>> = std.reactions().to_vec();
    with_ghost.push(Arc::new(GhostRule));
    assert!(
        !BehaviorCatalog::problems(
            Some(std.modes()),
            std.activities(),
            &clips,
            &layers,
            &with_ghost,
            &[],
        )
        .is_empty()
    );
    let ghost_mode = std.modes().adding(
        ModeSpec::new(Mode::new("m"))
            .with_parent(Mode::AWAKE)
            .with_traits(vec![UsesLifecycle::new(GhostLifecycle).into()]),
    );
    assert!(
        !BehaviorCatalog::problems(
            Some(&ghost_mode),
            std.activities(),
            &clips,
            &layers,
            std.reactions(),
            &[],
        )
        .is_empty()
    );
    assert!(
        BehaviorCatalog::problems(
            Some(std.modes()),
            std.activities(),
            &clips,
            &layers,
            std.reactions(),
            &[],
        )
        .is_empty()
    );
}
