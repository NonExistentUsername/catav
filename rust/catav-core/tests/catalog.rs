//! `CatKitTests/CatalogTests.swift`. Its `stubClip` is `support::stub_clip`.

mod support;

use catav_core::animation::animation_layer::LayerSpec;
use catav_core::animation::cat_animator::CatAnimator;
use catav_core::animation::clips::{Clip, ClipID, ClipKey, ClipSpec};
use catav_core::animation::pose::Pose;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::activity_picker::ActivityPicker;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, BrainOutput, Gaze};
use catav_core::behavior::catalog_builder::CatalogBuilder;
use catav_core::behavior::core_module::CoreModule;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_tree::{ModeSpec, ModeTree};
use catav_core::behavior::modes::strategies::AnimationLifecycle;
use catav_core::behavior::module::{BehaviorModule, ModuleID};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use std::collections::BTreeSet;
use std::sync::Arc;
use support::stub_clip;
use support::test_cat::TestCat;

fn std_catalog() -> Arc<BehaviorCatalog> {
    BehaviorCatalog::standard()
}

/// Swift's `problems(modes:activities:clips:)` with its defaults: the standard layers and
/// reactions, no props.
fn problems(modes: &ModeTree, activities: &[Activity], clips: &[ClipSpec]) -> Vec<String> {
    BehaviorCatalog::problems(
        Some(modes),
        activities,
        clips,
        &LayerSpec::standard(),
        std_catalog().reactions(),
        &[],
    )
}

fn std_clips() -> Vec<ClipSpec> {
    std_catalog().clips().values().cloned().collect()
}

fn output(mode: Mode, activity: Option<Activity>, gestures: Vec<Gesture>) -> BrainOutput {
    BrainOutput {
        mode,
        started_activity: activity,
        gestures,
        paw_commands: vec![],
        gaze: Gaze::None,
        in_zone: false,
        purring: false,
        decisions: vec![],
        props: vec![],
    }
}

fn animator() -> CatAnimator {
    CatAnimator::new(
        CatLayout::standard(),
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        std_catalog(),
    )
}

#[test]
fn standard_catalog_is_valid() {
    let s = std_catalog();
    assert_eq!(
        problems(s.modes(), s.activities(), &std_clips()),
        Vec::<String>::new()
    );
}

#[test]
fn activities_carry_todays_data() {
    let expected: [(&str, f64, f64, f64, bool); 9] = [
        ("wave", 2.2, 0.0, 0.0, false),
        ("lookAround", 2.6, 3.0, 3.0, true),
        ("earTwitch", 0.5, 3.0, 3.0, true),
        ("groom", 4.6, 2.0, 2.0, true),
        ("stretch", 2.8, 1.0, 1.0, true),
        ("yawn", 2.5, 1.0, 3.0, true),
        ("tailCurl", 2.4, 2.0, 2.0, true),
        ("sitShift", 1.6, 2.0, 2.0, true),
        ("slowBlink", 1.8, 2.0, 2.0, true),
    ];
    let snacks: BTreeSet<&str> = BTreeSet::from([
        "eatPopcorn",
        "refillPopcorn",
        "sipTea",
        "refillTea",
        "holdSparkler",
        "eatMeal",
        "wash",
        "litterTrip",
        "batPaperClip",
    ]);
    let s = std_catalog();
    let today: Vec<&Activity> = s
        .activities()
        .iter()
        .filter(|a| !snacks.contains(a.name))
        .collect(); // before popcorn and tea
    assert_eq!(today.len(), expected.len());
    for (a, e) in today.iter().zip(expected.iter()) {
        assert!(
            a.name == e.0
                && a.duration == e.1
                && a.weight == e.2
                && a.sleepy_weight == e.3
                && a.wakes == e.4,
            "{}",
            a.name
        );
        assert_eq!(a.clip, ClipID::new(e.0));
    }
}

/// Test-only: a module that registers one activity.
struct Chirper {
    activity: Activity,
}

impl BehaviorModule for Chirper {
    fn id(&self) -> ModuleID {
        ModuleID::new("chirper")
    }

    fn title(&self) -> &'static str {
        "Chirper"
    }

    fn summary(&self) -> &'static str {
        "Test-only."
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_activity(self.activity.clone());
    }
}

/// An activity is one value: name, numbers and clip together; the builder registers its clip.
#[test]
fn an_activity_is_one_declaration() {
    let chirp = Activity::new(
        "chirp",
        1.0,
        1.0,
        ClipSpec::new("chirp", false, |_| {
            Clip::new(0.8, vec![ClipKey::new(0.0, &[]), ClipKey::new(0.8, &[])])
        }),
    );
    assert_eq!(chirp.duration, 0.8);
    assert_eq!(chirp.clip, ClipID::new("chirp"));
    assert_eq!(chirp.clip_spec.clip().id(), ClipID::new("chirp"));
    let mut modules = BehaviorCatalog::standard_modules();
    modules.push(Arc::new(Chirper {
        activity: chirp.clone(),
    }));
    let catalog = CatalogBuilder::build(modules);
    assert!(catalog.activities().contains(&chirp));
    assert!(catalog.clips().contains_key(&ClipID::new("chirp")));
}

#[test]
fn gestures_play_registered_clips() {
    let s = std_catalog();
    for g in [
        Gesture::startle(),
        Gesture::gentle_wake(),
        Gesture::enter_tap(),
        Gesture::ears_flat(),
        Gesture::landing(),
    ] {
        assert!(s.clips().contains_key(&g.clip), "{}", g.name);
        assert_eq!(g.clip.name(), g.name);
    }
}

#[test]
fn only_todays_clips_mirror() {
    let s = std_catalog();
    let mirroring: BTreeSet<ClipID> = s
        .clips()
        .values()
        .filter(|c| c.mirrors_randomly)
        .map(|c| c.id)
        .collect();
    assert_eq!(
        mirroring,
        BTreeSet::from([
            ClipID::new("lookAround"),
            ClipID::new("earTwitch"),
            ClipID::new("sitShift")
        ])
    );
    // + perkUp, batPaperClip, welcomeBack, pickUpChip, patChip, smallPat, saveStamp, leanOnKey,
    // capsShout, putOnHeadphones, sipTea, refillTea, glanceUpLeft, glanceUpRight, holdSparkler,
    // caughtNapping, eatMeal, wash, litterTrip
    assert_eq!(s.clips().len(), 38);
}

#[test]
fn catalog_problems_detect_broken_references() {
    let s = std_catalog();
    let clips = std_clips();
    let acts = s.activities().to_vec();
    let orphan = Activity::new("orphan", 1.0, 1.0, stub_clip("nowhere"));
    let with = |extra: Activity| {
        let mut v = acts.clone();
        v.push(extra);
        v
    };
    assert!(!problems(s.modes(), &with(acts[0].clone()), &clips).is_empty());
    assert!(!problems(s.modes(), &with(orphan), &clips).is_empty());
    let mut more_clips = clips.clone();
    more_clips.push(Activity::groom().clip_spec);
    assert!(!problems(s.modes(), &acts, &more_clips).is_empty());
    let ghost_mode = s.modes().adding(
        ModeSpec::new(Mode::new("m"))
            .with_parent(Mode::AWAKE)
            .with_traits(vec![
                AnimationLifecycle::new(false, Some(ClipID::new("ghost")), vec![]).into(),
            ]),
    );
    assert!(!problems(&ghost_mode, &acts, &clips).is_empty());
    assert!(!problems(s.modes(), &[], &clips).is_empty());
}

#[test]
fn unknown_clip_is_ignored() {
    let mut a = animator();
    let mut b = animator();
    let ghost = Gesture::new("ghost", stub_clip("ghost"));
    for k in 0..10 {
        let t = (k as f64) / 30.0;
        let gestures = if k == 2 { vec![ghost.clone()] } else { vec![] };
        let pa = a.step(&output(Mode::IDLE, None, gestures), 1.0 / 30.0, t);
        let pb = b.step(&output(Mode::IDLE, None, vec![]), 1.0 / 30.0, t);
        assert_eq!(pa, pb);
    }
}

#[test]
fn activity_clips_clear_on_mode_entry() {
    let mut a = animator();
    let mut b = animator();
    let channels: [fn(&Pose) -> f64; 6] = [
        |p| p.head_offset.dy,
        |p| p.head_tilt,
        |p| p.mouth_open,
        |p| p.tongue,
        |p| p.ear_l,
        |p| p.ear_r,
    ];
    let differs = |p: &Pose, q: &Pose| channels.iter().any(|c| (c(p) - c(q)).abs() > 1e-9);
    let mut saw_groom = false;
    for k in 0..=24 {
        // 0 … 0.8 s
        let t = (k as f64) / 30.0;
        let mode = if t >= 0.5 { Mode::TYPING } else { Mode::IDLE };
        let activity = if k == 0 {
            Some(Activity::groom())
        } else {
            None
        };
        let pa = a.step(&output(mode, activity, vec![]), 1.0 / 30.0, t);
        let pb = b.step(&output(mode, None, vec![]), 1.0 / 30.0, t);
        if k == 12 {
            saw_groom = differs(&pa, &pb); // 0.4 s: the groom clip is visible
        }
        if k == 24 {
            assert!(!differs(&pa, &pb)); // 0.8 s: cleared when typing began
        }
    }
    assert!(saw_groom);
}

#[test]
fn picker_uses_catalog_weights() {
    let a = Activity::new("a", 1.0, 1.0, stub_clip("a"));
    let b = Activity::new("b", 1.0, 1.0, stub_clip("b"));
    let z = Activity::new("z", 0.0, 0.0, stub_clip("z"));
    let mut picker = ActivityPicker::new(3, vec![a, b, z.clone()]);
    let mut last: Option<Activity> = None;
    for _ in 0..200 {
        let p = picker.next(false);
        assert_ne!(p, Some(z.clone()));
        assert_ne!(p, last);
        last = p;
    }
}

// MARK: Review fixes

#[test]
fn a_catalog_with_nothing_to_pick_is_valid() {
    // Ruling R5: like Idle life switched off
    let s = std_catalog();
    let clips = std_clips();
    assert!(problems(s.modes(), &[Activity::wave()], &clips).is_empty());
    let core: Vec<Arc<dyn BehaviorModule>> = vec![Arc::new(CoreModule)];
    assert!(CatalogBuilder::problems(&core).is_empty());
    let mut cat = TestCat::with(
        Arc::new(CatalogBuilder::build(core)),
        BrainConfig::new(),
        5.0,
        false,
    );
    cat.run(120.0);
    assert!(cat.started_activities().is_empty());
    let mut picker = ActivityPicker::new(1, vec![Activity::wave()]);
    let picked = picker.next(false);
    assert_eq!(picked, None);
}

#[test]
fn catalog_problems_detect_missing_gesture_clips() {
    let s = std_catalog();
    let without_startle: Vec<ClipSpec> = s
        .clips()
        .values()
        .filter(|c| c.id != ClipID::new("startle"))
        .cloned()
        .collect();
    assert!(!problems(s.modes(), s.activities(), &without_startle).is_empty());
}

#[test]
fn picker_repeats_the_only_pickable_activity() {
    let chirp = Activity::new("chirp", 1.0, 1.0, Activity::groom().clip_spec);
    let mut picker = ActivityPicker::new(5, vec![chirp.clone(), Activity::wave()]);
    for sleepy in [false, true, false] {
        assert_eq!(picker.next(sleepy), Some(chirp.clone()));
    }
}
