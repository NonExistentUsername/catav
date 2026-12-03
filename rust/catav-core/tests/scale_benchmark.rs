//! `CatKitTests/ScaleBenchmark.swift`.
//!
//! A catalog far bigger than today's: 500 extra modes, 500 transitions to them and 500 reaction
//! rules, none of which ever fire — so every condition and every rule is checked, and fails, on
//! every frame. Like real ones, the rules do work every tick, and they and the conditions read a
//! module fact that a projection keeps up to date.
//!
//! Runs only with `CATAV_BENCH=1`, in release (the benchmark Swift's old bench target ran):
//! `CATAV_BENCH=1 cargo test --release --test scale_benchmark -- --nocapture`. Otherwise it returns
//! at once (Swift's `.enabled(if:)`), since timing a debug build would be noise.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::brain_facts::{BrainFacts, Fact};
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_tree::{ModeSpec, ModeTree, Transition};
use catav_core::behavior::modes::priority::Priority;
use catav_core::behavior::modes::strategies::Condition;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::reactions::reaction_rule::ReactionRule;
use catav_core::behavior::senses::projection::Projection;
use catav_core::behavior::senses::stimulus::Stimulus;
use catav_core::cat::Cat;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::math::min;
use std::sync::Arc;
use std::time::Instant;
use support::events::GoldenRunner;
use support::scenarios::GoldenScenario;

#[derive(Clone, Default)]
struct ScaleFact {
    value: i64,
}

impl Fact for ScaleFact {
    fn initial() -> ScaleFact {
        ScaleFact::default()
    }
}

#[derive(Debug)]
struct ScalePing;

impl Stimulus for ScalePing {}

/// Keeps `ScaleFact` changing every tick, as a real sense would.
#[derive(Clone)]
struct ScaleProjection;

impl Projection for ScaleProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn tick(&mut self, facts: &mut BrainFacts, t: f64) {
        facts.set_fact(ScaleFact {
            value: ((t * 30.0) as i64) % 7,
        });
    }
}

struct NeverHolds {
    index: i64,
}

impl Condition for NeverHolds {
    fn holds(&self, facts: &BrainFacts, _t: f64) -> bool {
        facts.fact::<ScaleFact>().value == self.index + 1_000_000
    }
}

struct NeverReacts;

impl ReactionRule for NeverReacts {
    fn gestures(&self) -> Vec<Gesture> {
        vec![]
    }

    fn react(&self, stimulus: &dyn Stimulus, _facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        stimulus.get::<ScalePing>().map(|_| Gesture::startle())
    }

    fn tick(&self, facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        if facts.fact::<ScaleFact>().value < 0 {
            Some(Gesture::startle())
        } else {
            None
        }
    }
}

fn enabled() -> bool {
    std::env::var("CATAV_BENCH").as_deref() == Ok("1")
}

fn scaled() -> Arc<BehaviorCatalog> {
    let std = BehaviorCatalog::standard();
    let modes: Vec<Mode> = (0..500)
        .map(|i| Mode::new(Box::leak(format!("m{i}").into_boxed_str())))
        .collect();
    // the transitions already include the specs' entries, so the specs go in without them
    let mut specs: Vec<ModeSpec> = std
        .modes()
        .specs()
        .iter()
        .map(|s| {
            let mut s = s.clone();
            s.entries = vec![];
            s
        })
        .collect();
    specs.extend(
        modes
            .iter()
            .map(|m| ModeSpec::new(*m).with_parent(Mode::AWAKE)),
    );
    let mut transitions = std.modes().transitions().to_vec();
    transitions.extend(modes.iter().enumerate().map(|(i, m)| {
        Transition::new(
            *m,
            NeverHolds { index: i as i64 },
            Priority::new(1_000 + i as i64),
        )
    }));
    let tree = ModeTree::new(specs, transitions);
    let mut projections = std.projections().to_vec();
    projections.push(Box::new(ScaleProjection));
    let mut reactions = std.reactions().to_vec();
    reactions.extend((0..500).map(|_| Arc::new(NeverReacts) as Arc<dyn ReactionRule>));
    Arc::new(BehaviorCatalog::from_parts(
        tree,
        std.activities().to_vec(),
        std.clips().values().cloned().collect(),
        std.layers().to_vec(),
        projections,
        reactions,
        vec![],
    ))
}

/// Every module's switch and option set explicitly, as the app's settings do: in the app the
/// option reads are map lookups, not the empty-map fast path.
fn app_shaped_config() -> BrainConfig {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(120.0);
    c.set_reactions_enabled(true);
    c.set_break_reminder(Some(50.0 * 60.0));
    c.modules.set_on(ModuleID::POPCORN, true);
    c.modules.set_on(ModuleID::SLEEP, true);
    c.modules.set_on(ModuleID::IDLE_LIFE, true);
    c.modules.set_on(ModuleID::PETTING, true);
    c
}

/// Best of `runs`, in µs per frame, for the typing scenario `zone`.
fn microseconds_per_frame(
    catalog: Arc<BehaviorCatalog>,
    config: Option<BrainConfig>,
    runs: usize,
) -> f64 {
    let s = GoldenScenario::by_name("zone");
    // Stable by time, as Swift's sort on (time, offset).
    let mut events: Vec<_> = s.events.iter().collect();
    events.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best = f64::INFINITY;
    for _ in 0..runs {
        let mut cat = Cat::new(
            KeyboardGeometry::make(PhysicalLayout::Ansi),
            config.clone().unwrap_or_else(|| s.config.clone()),
            42,
            0.0,
            catalog.clone(),
        );
        let mut next = 0;
        let mut k = 0u64;
        let start = Instant::now();
        while (k as f64) / s.fps <= s.duration + 1e-9 {
            let t = (k as f64) / s.fps;
            while next < events.len() && events[next].0 <= t + 1e-9 {
                GoldenRunner::apply(&events[next].1, events[next].0, &mut cat);
                next += 1;
            }
            cat.step(1.0 / s.fps, t);
            k += 1;
        }
        let d = start.elapsed().as_secs_f64();
        best = min(best, d / (k as f64) * 1e6);
    }
    best
}

#[test]
fn five_hundred_extra_behaviors_stay_within_the_frame_budget() {
    if !enabled() {
        return;
    }
    let standard = microseconds_per_frame(BehaviorCatalog::standard(), None, 10);
    let app_config =
        microseconds_per_frame(BehaviorCatalog::standard(), Some(app_shaped_config()), 10);
    let scaled = microseconds_per_frame(scaled(), None, 10);
    println!("BENCH standard {standard:.2} µs/frame");
    println!("BENCH app-config {app_config:.2} µs/frame");
    println!("BENCH scaled {scaled:.2} µs/frame (+500 modes, +500 transitions, +500 rules)");
    // 100 µs/frame ≈ 0.6 % of one core at 60 fps, for 5× more behaviors than we expect to ship
    assert!(scaled < 100.0);
}
