//! `CatKitTests/CatalogBuilderTests.swift`.

mod support;

use catav_core::animation::animation_layer::LayerSpec;
use catav_core::animation::clips::{Clip, ClipKey, ClipSpec};
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::{BehaviorCatalog, Owners};
use catav_core::behavior::catalog_builder::CatalogBuilder;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::brain_facts::BrainFacts;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_traits::StatusText;
use catav_core::behavior::modes::mode_tree::{Entry, ModeSpec, Transition};
use catav_core::behavior::modes::priority::Priority;
use catav_core::behavior::modes::strategies::When;
use catav_core::behavior::module::{BehaviorModule, ModuleID};
use catav_core::behavior::props::{Prop, PropID};
use catav_core::behavior::reactions::reaction_rule::ReactionRule;
use std::sync::Arc;
use support::{HeadDipLayer, NudgeEveryTick, PointerInRightEdge, stub_clip};

/// Test-only: a module whose parts are whatever `parts` registers.
struct TestModule {
    id: ModuleID,
    parts: Box<dyn Fn(&mut CatalogBuilder) + Send + Sync>,
}

impl TestModule {
    fn make(
        name: &'static str,
        parts: impl Fn(&mut CatalogBuilder) + Send + Sync + 'static,
    ) -> Arc<dyn BehaviorModule> {
        Arc::new(TestModule {
            id: ModuleID::new(name),
            parts: Box::new(parts),
        })
    }

    fn empty(name: &'static str) -> Arc<dyn BehaviorModule> {
        TestModule::make(name, |_| {})
    }
}

impl BehaviorModule for TestModule {
    fn id(&self) -> ModuleID {
        self.id
    }

    fn title(&self) -> &'static str {
        self.id.name()
    }

    fn summary(&self) -> &'static str {
        "Test-only."
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        (self.parts)(catalog)
    }
}

fn layer(name: &'static str) -> LayerSpec {
    LayerSpec::new(name, |_, _| Box::new(HeadDipLayer::default()))
}

// Test-only parts of a small module: a mode and its transition, an activity, a prop and two layers.
const NOOK: Mode = Mode::new("nook");
const NOOK_BOX: PropID = PropID::new("nookBox");

fn chirp() -> Activity {
    Activity::new("chirp", 1.0, 1.0, stub_clip("chirp"))
}

struct NookBox;

impl Prop for NookBox {
    fn id(&self) -> PropID {
        NOOK_BOX
    }

    fn state(&self, _facts: &BrainFacts, _t: f64) -> Option<f64> {
        None
    }
}

/// Test-only: a rule that can play `gesture` (and never does).
struct Plays {
    gesture: Gesture,
}

impl ReactionRule for Plays {
    fn gestures(&self) -> Vec<Gesture> {
        vec![self.gesture.clone()]
    }
}

type Step = Box<dyn Fn(&mut CatalogBuilder)>;

/// The nook module's parts in its natural order, or each part before what it depends on.
fn nook_module(reversed: bool) -> Arc<dyn BehaviorModule> {
    TestModule::make("nook", move |catalog| {
        let mut steps: Vec<Step> = vec![
            Box::new(|c| c.add_mode(ModeSpec::new(NOOK).with_parent(Mode::AWAKE))),
            Box::new(|c| {
                c.add_transition(Transition::new(
                    NOOK,
                    PointerInRightEdge,
                    Priority::AMBIENT - 50,
                ))
            }),
            Box::new(|c| c.add_activity(chirp())),
            Box::new(|c| c.add_prop(NookBox)),
            Box::new(|c| c.add_layer(layer("nookBase"))),
            Box::new(|c| c.add_layer_after(layer("nookDip"), "nookBase")),
        ];
        if reversed {
            steps.reverse();
        }
        for step in &steps {
            step(catalog);
        }
    })
}

/// The standard modules followed by `extra`.
fn with_standard(extra: Vec<Arc<dyn BehaviorModule>>) -> Vec<Arc<dyn BehaviorModule>> {
    let mut modules = BehaviorCatalog::standard_modules();
    modules.extend(extra);
    modules
}

fn layer_names(c: &BehaviorCatalog) -> Vec<&'static str> {
    c.layers().iter().map(|l| l.name).collect()
}

#[test]
fn parts_in_any_order_build_the_same_catalog() {
    let natural = CatalogBuilder::build(with_standard(vec![nook_module(false)]));
    let reversed = CatalogBuilder::build(with_standard(vec![nook_module(true)]));
    let activity_names =
        |c: &BehaviorCatalog| c.activities().iter().map(|a| a.name).collect::<Vec<_>>();
    let targets = |c: &BehaviorCatalog| {
        c.modes()
            .transitions()
            .iter()
            .map(|t| t.to)
            .collect::<Vec<_>>()
    };
    assert_eq!(activity_names(&reversed), activity_names(&natural));
    assert_eq!(layer_names(&reversed), layer_names(&natural));
    assert_eq!(targets(&reversed), targets(&natural));
    let names = layer_names(&natural);
    assert_eq!(names[names.len() - 2..], ["nookBase", "nookDip"]);
    assert_eq!(reversed.owner_of_mode(NOOK), ModuleID::new("nook"));
    assert_eq!(reversed.owner_of_activity(&chirp()), ModuleID::new("nook"));
    assert_eq!(
        reversed
            .modes()
            .transitions()
            .iter()
            .find(|t| t.to == NOOK)
            .map(|t| t.owner()),
        Some(ModuleID::new("nook"))
    );
    let r = ModuleID::REACTIONS;
    assert_eq!(
        reversed.owners().props,
        vec![
            ModuleID::CORE,
            r,
            r,
            ModuleID::POPCORN,
            ModuleID::POPCORN,
            ModuleID::HEADPHONES,
            ModuleID::CHRISTMAS,
            ModuleID::CHRISTMAS,
            ModuleID::CHRISTMAS,
            ModuleID::NEW_YEAR,
            ModuleID::NEW_YEAR,
            ModuleID::NEW_YEAR,
            ModuleID::NEW_YEAR,
            ModuleID::NEW_YEAR,
            ModuleID::KEYBOARD_BACKLIGHT,
            ModuleID::ROUTINES,
            ModuleID::ROUTINES,
            ModuleID::ROUTINES,
            ModuleID::NIGHT_EYES,
            ModuleID::BATTERY,
            ModuleID::new("nook"),
        ]
    );
}

#[test]
fn all_problems_are_reported_together() {
    let broken = TestModule::make("broken", |catalog| {
        catalog.add_layer_after(layer("stray"), "nowhere");
        catalog.add_activity(Activity::groom()); // idle life has it already
    });
    let problems = CatalogBuilder::problems(&with_standard(vec![broken]));
    assert!(
        problems
            .iter()
            .any(|p| p.contains("stray") && p.contains("nowhere"))
    );
    assert!(problems.contains(&"duplicate activity groom".to_string()));
}

#[test]
fn duplicate_module_ids_are_rejected() {
    assert_eq!(
        CatalogBuilder::problems(&with_standard(vec![TestModule::empty("core")])),
        vec!["duplicate module core"]
    );
}

#[test]
fn a_transition_to_a_mode_no_module_registers_is_rejected() {
    let stray = TestModule::make("stray", |c| {
        c.add_transition(Transition::new(
            NOOK,
            PointerInRightEdge,
            Priority::AMBIENT - 50,
        ))
    });
    let problems = CatalogBuilder::problems(&with_standard(vec![stray]));
    assert_eq!(problems.len(), 1);
    assert!(problems.first().is_some_and(|p| p.contains("nook")));
}

/// One gesture played by several rules brings its clip once; a different clip under an id already
/// taken, another gesture's or an activity's, is a problem.
#[test]
fn gesture_clip_clashes_are_reported() {
    let glance = Gesture::new("glance", stub_clip("glance"));
    let other_glance = Gesture::new(
        "glance",
        ClipSpec::new("glance", false, |_| {
            Clip::new(2.0, vec![ClipKey::new(0.0, &[]), ClipKey::new(2.0, &[])])
        }),
    );
    // Idle life's stretch activity has that clip id.
    let stretch = Gesture::new("stretch", stub_clip("stretch"));
    let plays = |name: &'static str, gesture: &Gesture| {
        let gesture = gesture.clone();
        TestModule::make(name, move |c| {
            c.add_reaction(Plays {
                gesture: gesture.clone(),
            })
        })
    };
    let problems =
        |modules: Vec<Arc<dyn BehaviorModule>>| CatalogBuilder::problems(&with_standard(modules));
    assert_eq!(
        problems(vec![plays("a", &glance), plays("b", &glance)]),
        Vec::<String>::new()
    );
    assert_eq!(
        problems(vec![plays("a", &glance), plays("b", &other_glance)]),
        vec!["duplicate clip glance"]
    );
    assert_eq!(
        problems(vec![plays("a", &stretch)]),
        vec!["duplicate clip stretch"]
    );
}

/// Review Focus 4: an anchor resolves once every module has registered, whatever the module order.
#[test]
fn layer_anchored_to_a_later_modules_layer_resolves() {
    let a = TestModule::make("a", |c| c.add_layer_after(layer("a"), "b"));
    let b = TestModule::make("b", |c| c.add_layer(layer("b")));
    let catalog = CatalogBuilder::build(with_standard(vec![a, b]));
    let mut expected = layer_names(&BehaviorCatalog::standard());
    expected.extend(["b", "a"]);
    assert_eq!(layer_names(&catalog), expected);
}

#[test]
fn standard_is_the_feature_modules() {
    let std = BehaviorCatalog::standard();
    assert_eq!(
        std.modules().iter().map(|m| m.id()).collect::<Vec<_>>(),
        [
            ModuleID::CORE,
            ModuleID::SLEEP,
            ModuleID::IDLE_LIFE,
            ModuleID::PETTING,
            ModuleID::REACTIONS,
            ModuleID::BREAK_REMINDERS,
            ModuleID::POPCORN,
            ModuleID::HEADPHONES,
            ModuleID::CHRISTMAS,
            ModuleID::NEW_YEAR,
            ModuleID::DOZING,
            ModuleID::KEYBOARD_BACKLIGHT,
            ModuleID::ROUTINES,
            ModuleID::WELCOME_BACK,
            ModuleID::NIGHT_EYES,
            ModuleID::BATTERY,
            ModuleID::MUSIC,
        ]
    );
    assert_eq!(std.owner_of_mode(Mode::ASLEEP), ModuleID::SLEEP);
    assert_eq!(std.owner_of_mode(Mode::PETTING), ModuleID::PETTING);
    assert_eq!(
        std.owner_of_mode(Mode::BREAK_NUDGE),
        ModuleID::BREAK_REMINDERS
    );
    assert_eq!(std.owner_of_mode(Mode::WATCHING_VIDEO), ModuleID::POPCORN);
    assert_eq!(std.owner_of_mode(Mode::TYPING), ModuleID::CORE);
    assert_eq!(
        std.owner_of_activity(&Activity::groom()),
        ModuleID::IDLE_LIFE
    );
    assert_eq!(std.owner_of_activity(&Activity::wave()), ModuleID::CORE);
    assert_eq!(
        std.owner_of_activity(&Activity::eat_popcorn()),
        ModuleID::POPCORN
    );
    assert_eq!(
        std.modes()
            .transitions()
            .iter()
            .filter(|t| t.owner() == ModuleID::POPCORN)
            .map(|t| t.to)
            .collect::<Vec<_>>(),
        [Mode::WATCHING_VIDEO]
    );
    assert_eq!(std.owners().reactions, standard_reaction_owners());
    assert_eq!(std.owners().props, standard_prop_owners());
    let idle = [
        "lookAround",
        "earTwitch",
        "groom",
        "stretch",
        "yawn",
        "tailCurl",
        "sitShift",
        "slowBlink",
    ];
    let names: Vec<&str> = std.activities().iter().map(|a| a.name).collect();
    assert_eq!(
        names
            .iter()
            .filter(|n| idle.contains(n))
            .copied()
            .collect::<Vec<_>>(),
        idle
    );
    assert!(
        ["wave", "eatPopcorn", "refillPopcorn"]
            .iter()
            .all(|n| names.contains(n))
    );
    assert_eq!(names.len(), 18);
}

/// The standard catalog's reaction owners, in order.
fn standard_reaction_owners() -> Vec<ModuleID> {
    let r = ModuleID::REACTIONS;
    vec![
        ModuleID::CORE,
        r,
        r,
        r,
        r,
        r,
        r,
        ModuleID::HEADPHONES,
        ModuleID::NEW_YEAR,
        ModuleID::WELCOME_BACK,
        ModuleID::BATTERY,
    ]
}

/// The standard catalog's prop owners, in order.
fn standard_prop_owners() -> Vec<ModuleID> {
    let r = ModuleID::REACTIONS;
    vec![
        ModuleID::CORE,
        r,
        r,
        ModuleID::POPCORN,
        ModuleID::POPCORN,
        ModuleID::HEADPHONES,
        ModuleID::CHRISTMAS,
        ModuleID::CHRISTMAS,
        ModuleID::CHRISTMAS,
        ModuleID::NEW_YEAR,
        ModuleID::NEW_YEAR,
        ModuleID::NEW_YEAR,
        ModuleID::NEW_YEAR,
        ModuleID::NEW_YEAR,
        ModuleID::KEYBOARD_BACKLIGHT,
        ModuleID::ROUTINES,
        ModuleID::ROUTINES,
        ModuleID::ROUTINES,
        ModuleID::NIGHT_EYES,
        ModuleID::BATTERY,
    ]
}

/// Popcorn's menu status used to fall back to the root's text.
#[test]
fn watching_video_has_its_own_status_text() {
    assert_eq!(
        BehaviorCatalog::standard()
            .modes()
            .resolved(Mode::WATCHING_VIDEO)
            .get::<StatusText>()
            .text,
        "Watching with you"
    );
}

/// A mode's entries become transitions owned by the module that registered the mode.
#[test]
fn entries_are_owned_by_their_modes_module() {
    let cave = Mode::new("cave");
    let module = TestModule::make("cave", move |c| {
        let entry = Entry::new(When::new("Never", |_, _| false), Priority::AMBIENT - 50);
        c.add_mode(
            ModeSpec::new(cave)
                .with_parent(Mode::AWAKE)
                .with_entries(vec![entry]),
        )
    });
    let catalog = CatalogBuilder::build(with_standard(vec![module]));
    let owner = |m: Mode| {
        catalog
            .modes()
            .transitions()
            .iter()
            .find(|t| t.to == m)
            .map(|t| t.owner())
    };
    assert_eq!(owner(cave), Some(ModuleID::new("cave")));
    assert_eq!(owner(Mode::TYPING), Some(ModuleID::CORE));
}

/// `adding_…` keeps the modules and who owns what; the parts it adds are core's.
#[test]
fn adding_keeps_owners_and_gives_new_parts_to_core() {
    let std = BehaviorCatalog::standard();
    let added = std
        .adding_reaction(NudgeEveryTick::new(Priority::AMBIENT), vec![])
        .adding_prop(NookBox)
        .adding_activity(chirp());
    let ids = |c: &BehaviorCatalog| c.modules().iter().map(|m| m.id()).collect::<Vec<_>>();
    assert_eq!(ids(&added), ids(&std));
    assert_eq!(added.owner_of_mode(Mode::WATCHING_VIDEO), ModuleID::POPCORN);
    assert_eq!(
        added.owner_of_activity(&Activity::eat_popcorn()),
        ModuleID::POPCORN
    );
    assert_eq!(added.owner_of_activity(&chirp()), ModuleID::CORE);
    let mut reactions = standard_reaction_owners();
    reactions.push(ModuleID::CORE);
    assert_eq!(added.owners().reactions, reactions);
    let mut props = standard_prop_owners();
    props.push(ModuleID::CORE);
    assert_eq!(added.owners().props, props);
}

/// The switches pair each reaction and prop with its owner: a catalog whose owners don't line up is rejected.
#[test]
#[should_panic(expected = "owners misaligned")]
fn misaligned_owners_are_rejected() {
    let std = BehaviorCatalog::standard();
    let _ = BehaviorCatalog::new(
        std.modules().to_vec(),
        std.modes().clone(),
        std.activities().to_vec(),
        std.clips().values().cloned().collect(),
        std.layers().to_vec(),
        std.projections().to_vec(),
        std.reactions().to_vec(),
        std.props().to_vec(),
        Owners::default(),
    );
}

/// Today's catalog, part for part: the builder reproduces every order that affects behavior.
#[test]
fn standard_keeps_todays_orders() {
    let std = BehaviorCatalog::standard();
    assert_eq!(
        std.activities().iter().map(|a| a.name).collect::<Vec<_>>(),
        [
            "wave",
            "lookAround",
            "earTwitch",
            "groom",
            "stretch",
            "yawn",
            "tailCurl",
            "sitShift",
            "slowBlink",
            "eatPopcorn",
            "refillPopcorn",
            "sipTea",
            "refillTea",
            "holdSparkler",
            "eatMeal",
            "wash",
            "litterTrip",
            "batPaperClip",
        ]
    );
    assert_eq!(
        std.projections()
            .iter()
            .map(|p| p.name())
            .collect::<Vec<_>>(),
        [
            "KeyboardProjection",
            "PointerProjection",
            "SystemProjection",
            "RequestsProjection",
            "CalendarProjection",
            "ShortcutsProjection",
            "PopcornProjection",
            "HeadphonesProjection",
            "ChristmasProjection",
            "NewYearProjection",
            "DozeProjection",
            "KeyboardBacklightProjection",
            "RoutinesProjection",
            "WelcomeBackProjection",
            "NightProjection",
            "BatteryProjection",
            "MusicProjection",
        ]
    );
    assert_eq!(
        std.reactions().iter().map(|r| r.name()).collect::<Vec<_>>(),
        [
            "LandingRule",
            "EnterTapRule",
            "DeleteSpreeRule",
            "CopyPasteRule",
            "SaveRule",
            "HeldKeyRule",
            "CapsShoutRule",
            "PutOnHeadphonesRule",
            "GlanceUpRule",
            "WelcomeBackRule",
            "PlugInRule",
        ]
    );
    assert_eq!(std.clips().len(), 38);
    assert_eq!(
        std.props()
            .iter()
            .map(|p| p.id().name())
            .collect::<Vec<_>>(),
        [
            "capsLockLight",
            "copyChip",
            "pasteRipple",
            "popcornBucket",
            "teaMug",
            "headphones",
            "santaHat",
            "fallingSnow",
            "settledSnow",
            "garland",
            "holidayScarf",
            "fireworks",
            "countdown",
            "sparkler",
            "keyboardBacklight",
            "foodBowl",
            "litterPuffs",
            "paperClip",
            "nightLight",
            "chargingBolt",
        ]
    );
    let priorities: Vec<Priority> = std
        .modes()
        .transitions()
        .iter()
        .map(|t| t.priority)
        .collect();
    let mut sorted = priorities.clone();
    sorted.sort_by(|a, b| b.cmp(a));
    assert_eq!(priorities, sorted);
}
