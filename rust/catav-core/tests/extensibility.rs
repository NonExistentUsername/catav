//! `CatKitTests/ExtensibilityTests.swift`: behavior in the domain's own words, and proof that a new
//! behavior plugs in as one module. `PointerInRightEdge`, `HeadDip` and `HeadDipLayer` (shared
//! with other suites in Swift) live in `support`.

mod support;

use catav_core::animation::animation_layer::LayerSpec;
use catav_core::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel};
use catav_core::behavior::activity::Activity;
use catav_core::behavior::activity_picker::ActivityPicker;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::catalog_builder::CatalogBuilder;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::brain_facts::{ActivityClock, BrainFacts, Fact};
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_traits::UsesActivities;
use catav_core::behavior::modes::mode_tree::{Entry, ModeSpec};
use catav_core::behavior::modes::priority::{Priority, Rank};
use catav_core::behavior::modes::strategies::{ActivityStrategy, When};
use catav_core::behavior::module::{BehaviorModule, ModuleID};
use catav_core::behavior::module_settings::{SettingKey, SettingSpec};
use catav_core::behavior::reactions::reaction_rule::ReactionRule;
use catav_core::behavior::senses::projection::Projection;
use catav_core::behavior::senses::stimulus::Stimulus;
use catav_core::geom::Point;
use catav_core::keyboard::key_code::KeyCode;
use std::sync::Arc;
use support::test_cat::TestCat;
use support::{HeadDip, HeadDipLayer, PointerInRightEdge};

/// Test-only new sense: the frontmost app changed.
#[derive(Debug)]
struct AppSwitched;

impl Stimulus for AppSwitched {}

/// Test-only: a glance when the frontmost app changes.
struct GlanceOnSwitch;

impl GlanceOnSwitch {
    fn glance() -> Gesture {
        Gesture::new(
            "glance",
            ClipSpec::new("glance", false, |_| {
                Clip::new(
                    0.5,
                    vec![
                        ClipKey::new(0.0, &[]),
                        ClipKey::new(0.25, &[(PoseChannel::EarL, -0.3)]),
                        ClipKey::new(0.5, &[]),
                    ],
                )
            }),
        )
    }
}

impl ReactionRule for GlanceOnSwitch {
    fn gestures(&self) -> Vec<Gesture> {
        vec![Self::glance()]
    }

    fn react(&self, stimulus: &dyn Stimulus, _facts: &BrainFacts, _t: f64) -> Option<Gesture> {
        stimulus.get::<AppSwitched>().map(|_| Self::glance())
    }
}

// MARK: - A complete module, in one place (the worked example in the README)

#[derive(Debug)]
struct Shaken;

impl Stimulus for Shaken {}

/// What the module remembers: when the pointer was last shaken.
#[derive(Clone, Default)]
struct Shake {
    at: Option<f64>,
}

impl Fact for Shake {
    fn initial() -> Shake {
        Shake::default()
    }
}

#[derive(Clone)]
struct ShakeProjection;

impl Projection for ShakeProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(self.clone())
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, t: f64) {
        if stimulus.get::<Shaken>().is_some() {
            let mut shake = facts.fact::<Shake>();
            shake.at = Some(t);
            facts.set_fact(shake);
        }
    }
}

/// While in the zoomies mood, one zoom after another, with a pause between unless the "fast"
/// option is on.
struct ZoomStrategy;

impl ActivityStrategy for ZoomStrategy {
    fn cancels_current_activity(&self) -> bool {
        false
    }

    fn tick(
        &self,
        clock: &mut ActivityClock,
        _picker: &mut ActivityPicker,
        facts: &BrainFacts,
        t: f64,
    ) -> Option<Activity> {
        if t < clock.activity_until {
            return None;
        }
        // the option, read from the config
        let pause = if facts.config.modules.get(ZoomiesModule::FAST) {
            0.0
        } else {
            1.5
        };
        clock.activity_until = t + ZoomiesModule::zoom().duration + pause;
        Some(ZoomiesModule::zoom())
    }
}

const ZOOMIES_MODE: Mode = Mode::new("zoomies");
const ZOOMIES: ModuleID = ModuleID::new("zoomies");

/// A whole feature: a mood that starts when the pointer is shaken, the activity it plays, and an
/// option.
struct ZoomiesModule;

impl ZoomiesModule {
    const FAST: SettingKey<bool> = SettingKey::new(ZOOMIES, "fast", false);

    fn zoom() -> Activity {
        Activity::new(
            "zoom",
            0.0,
            0.0,
            ClipSpec::new("zoom", false, |_| {
                Clip::new(
                    0.8,
                    vec![
                        ClipKey::new(0.0, &[]),
                        ClipKey::new(0.4, &[(PoseChannel::EarL, -0.5), (PoseChannel::EarR, -0.5)]),
                        ClipKey::new(0.8, &[]),
                    ],
                )
            }),
        )
    }
}

impl BehaviorModule for ZoomiesModule {
    fn id(&self) -> ModuleID {
        ZOOMIES
    }

    fn title(&self) -> &'static str {
        "Zoomies"
    }

    fn summary(&self) -> &'static str {
        "The cat dashes about when you shake the pointer."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![SettingSpec::toggle(Self::FAST, "Faster")]
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_mode(
            ModeSpec::new(ZOOMIES_MODE)
                .with_parent(Mode::AWAKE)
                .with_traits(vec![UsesActivities::new(ZoomStrategy).into()])
                .with_entries(vec![Entry::ranked(
                    When::new("PointerShaken", |f, t| {
                        t - f.fact::<Shake>().at.unwrap_or(-100.0) < 3.0
                    }),
                    Rank::AMBIENT
                        .below(&[Mode::DROWSY])
                        .above(&[Mode::BATTERY_LOW]),
                )]),
        );
        catalog.add_activity(Self::zoom());
        catalog.add_projection(ShakeProjection);
    }
}

// MARK: - Small modules: parts the whole example doesn't use

/// A weighted activity: it joins the idle cat's random picks.
struct ChirpModule;

impl ChirpModule {
    fn chirp() -> Activity {
        Activity::new(
            "chirp",
            1000.0,
            1000.0,
            ClipSpec::new("chirp", false, |_| {
                Clip::new(
                    1.0,
                    vec![
                        ClipKey::new(0.0, &[]),
                        ClipKey::new(0.5, &[(PoseChannel::EarL, -0.5)]),
                        ClipKey::new(1.0, &[]),
                    ],
                )
            }),
        )
    }
}

impl BehaviorModule for ChirpModule {
    fn id(&self) -> ModuleID {
        ModuleID::new("chirp")
    }

    fn title(&self) -> &'static str {
        "Chirp"
    }

    fn summary(&self) -> &'static str {
        "Test-only."
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_activity(Self::chirp());
    }
}

const WATCHING_CORNER: Mode = Mode::new("watchingCorner");

/// A mode with a trait of its own, and the animation layer that reads it (left out with
/// `with_layer: false`).
struct HeadDipModule {
    with_layer: bool,
}

impl BehaviorModule for HeadDipModule {
    fn id(&self) -> ModuleID {
        ModuleID::new("headDip")
    }

    fn title(&self) -> &'static str {
        "Head dip"
    }

    fn summary(&self) -> &'static str {
        "Test-only."
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_mode(
            ModeSpec::new(WATCHING_CORNER)
                .with_parent(Mode::AWAKE)
                .with_traits(vec![HeadDip { amount: 2.0 }.into()])
                .with_entries(vec![Entry::new(PointerInRightEdge, Priority::AMBIENT - 50)]),
        );
        if self.with_layer {
            catalog.add_layer_before(
                LayerSpec::new("headDip", |_, _| Box::new(HeadDipLayer::default())),
                "paws",
            );
        }
    }
}

/// A reaction rule: its gesture brings its own clip.
struct GlanceModule;

impl BehaviorModule for GlanceModule {
    fn id(&self) -> ModuleID {
        ModuleID::new("glance")
    }

    fn title(&self) -> &'static str {
        "Glance"
    }

    fn summary(&self) -> &'static str {
        "Test-only."
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_reaction(GlanceOnSwitch);
    }
}

/// The standard modules plus `extra`, built.
fn with(extra: impl BehaviorModule + 'static) -> Arc<BehaviorCatalog> {
    let mut modules = BehaviorCatalog::standard_modules();
    modules.push(Arc::new(extra));
    Arc::new(CatalogBuilder::build(modules))
}

fn cat(catalog: Arc<BehaviorCatalog>, config: BrainConfig) -> TestCat {
    TestCat::with(catalog, config, 30.0, false)
}

// MARK: - ExtensibilityTests

#[test]
fn typing_then_silence_returns_to_idle() {
    let mut cat = TestCat::new();
    cat.r#type("hi", 0.5, 0.12);
    cat.run(1.0);
    assert_eq!(cat.mode(), Mode::TYPING);
    cat.run(3.0);
    assert_eq!(cat.mode(), Mode::IDLE);
    assert!(cat.gestures().is_empty());
}

#[test]
fn return_gets_a_paw_tap() {
    let mut cat = TestCat::new();
    cat.press(KeyCode::RETURN, 1.0);
    cat.run(1.1);
    assert_eq!(cat.gestures(), [Gesture::enter_tap()]);
}

/// A weighted activity in a module is picked while the cat is idle, and its clip plays.
#[test]
fn a_modules_activity_is_picked_when_idle() {
    let mut cat = cat(with(ChirpModule), BrainConfig::new());
    let frames = cat.run(40.0);
    let i = frames
        .iter()
        .position(|f| f.output.started_activity == Some(ChirpModule::chirp()))
        .expect("the chirp is picked");
    assert!(frames[i + 15].pose.ear_l < -0.4); // 0.5 s into the clip
}

/// A module's own trait reaches the animation through its own layer.
#[test]
fn a_modules_layer_reads_its_modes_trait() {
    let mut a = cat(with(HeadDipModule { with_layer: true }), BrainConfig::new());
    let mut b = cat(
        with(HeadDipModule { with_layer: false }),
        BrainConfig::new(),
    );
    a.pointer(Point::new(190.0, 50.0), 1.0);
    b.pointer(Point::new(190.0, 50.0), 1.0);
    a.run(0.5);
    b.run(0.5);
    assert!((a.pose().head_offset.dy - b.pose().head_offset.dy).abs() < 1e-9); // idle: the trait is 0
    a.run(2.0);
    b.run(2.0);
    assert_eq!(a.mode(), WATCHING_CORNER);
    assert!(((a.pose().head_offset.dy - b.pose().head_offset.dy) - 2.0).abs() < 1e-9); // watchingCorner: dips by 2
}

/// A module's reaction rule plays its gesture on its stimulus; the gesture's clip came with the rule.
#[test]
fn a_modules_reaction_plays_its_gesture() {
    let mut cat = cat(with(GlanceModule), BrainConfig::new());
    cat.run(1.0);
    cat.send(AppSwitched, 1.0);
    cat.run(1.1);
    assert!(cat.gestures().contains(&GlanceOnSwitch::glance()));
}

/// A whole module in one file: its mood, activity, sense and option. Switching it off removes it
/// all.
#[test]
fn a_complete_module_in_one_file() {
    let catalog = with(ZoomiesModule);
    let mut on = cat(catalog.clone(), BrainConfig::new());
    on.run(1.0);
    assert_eq!(on.mode(), Mode::IDLE);
    on.send(Shaken, 1.0);
    on.run(2.0);
    assert_eq!(on.mode(), ZOOMIES_MODE);
    assert!(on.started_activities().contains(&ZoomiesModule::zoom()));

    let mut config = BrainConfig::new();
    config.modules.set_on(ZOOMIES, false);
    let mut off = cat(catalog, config);
    off.send(Shaken, 1.0);
    off.run(2.0);
    assert_eq!(off.mode(), Mode::IDLE);
    assert!(off.started_activities().is_empty());

    let names: Vec<&str> = ZoomiesModule.settings().iter().map(|s| s.name).collect();
    assert_eq!(names, ["fast"]);
}

/// An option is read from the config: with "fast" on, the cat zooms more often.
#[test]
fn a_module_reads_its_option() {
    fn zooms(fast: bool) -> usize {
        let mut config = BrainConfig::new();
        config.modules.set(ZoomiesModule::FAST, fast);
        let mut cat = cat(with(ZoomiesModule), config);
        cat.send(Shaken, 1.0);
        cat.run(4.0);
        cat.started_activities()
            .iter()
            .filter(|a| **a == ZoomiesModule::zoom())
            .count()
    }
    assert!(zooms(true) > zooms(false));
}
