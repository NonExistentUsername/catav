//! `CatKitTests/WakeCallTests.swift`.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, CatBrain};
use catav_core::behavior::catalog_builder::CatalogBuilder;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_tree::{Entry, ModeSpec};
use catav_core::behavior::modes::priority::Rank;
use catav_core::behavior::modes::strategies::When;
use catav_core::behavior::module::{BehaviorModule, ModuleID};
use catav_core::behavior::senses::projection::Projection;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use std::sync::Arc;
use support::frame_at;
use support::test_cat::TestCat;

// Test-only module: from t = 30 it calls the cat up for a mode of its own.
const TESTER: ModuleID = ModuleID::new("tester");
const UP: Mode = Mode::new("up");

#[derive(Clone)]
struct CallerProjection;

impl Projection for CallerProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        if t >= 30.0 {
            facts.wake_calls.insert(TESTER);
        } else {
            facts.wake_calls.remove(&TESTER);
        }
    }
}

struct CallerModule;

impl BehaviorModule for CallerModule {
    fn id(&self) -> ModuleID {
        TESTER
    }

    fn title(&self) -> &'static str {
        "Tester"
    }

    fn summary(&self) -> &'static str {
        "Calls the cat up."
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(CallerProjection);
        catalog.add_mode(ModeSpec::new(UP).with_parent(Mode::AWAKE).with_entries(
            vec![Entry::ranked(
                    When::new("called", |f, _| f.wake_calls.contains(&TESTER)),
                    Rank::REST
                        .above(&[Mode::ASLEEP, Mode::ROUTINE, Mode::WATCHING_VIDEO])
                        .below(&[Mode::NEW_YEARS_EVE]),
                )],
        ));
    }
}

fn catalog() -> Arc<BehaviorCatalog> {
    let mut modules = BehaviorCatalog::standard_modules();
    modules.push(Arc::new(CallerModule));
    Arc::new(CatalogBuilder::build(modules))
}

fn cat(nap_at: Option<f64>) -> TestCat {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(12.0);
    let mut cat = TestCat::with(catalog(), c, 10.0, false);
    if let Some(t) = nap_at {
        cat.nap(t);
    }
    cat.run(32.0);
    cat
}

fn mode(cat: &TestCat, t: f64) -> Mode {
    frame_at(cat, t).output.mode
}

#[test]
fn a_wake_call_lets_a_module_take_the_cat() {
    let c = cat(None);
    assert_eq!(mode(&c, 25.0), Mode::ASLEEP);
    assert_eq!(mode(&c, 31.0), UP);
}

#[test]
fn an_off_modules_wake_call_is_ignored() {
    let mut c = BrainConfig::new();
    c.modules.set_on(TESTER, false);
    let mut brain = CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        c,
        1,
        0.0,
        catalog(),
    );
    brain.tick(31.0);
    assert!(brain.facts().wake_calls.is_empty());
}

#[test]
fn nap_now_ignores_wake_calls() {
    // Review Focus 4 (engine plan)
    let c = cat(Some(20.0));
    assert_eq!(mode(&c, 31.0), Mode::ASLEEP);
}
