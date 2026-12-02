//! `CatKitTests/TraitTests.swift` (`trait` is a Rust keyword).

mod support;

use catav_core::animation::layers::blink_layer::Blinking;
use catav_core::animation::layers::breathing_layer::Breathing;
use catav_core::animation::layers::clip_layer::Kneading;
use catav_core::animation::layers::ear_flick_layer::EarFlicks;
use catav_core::animation::layers::mode_pose_layer::{AnticipatesGrab, Smoothing};
use catav_core::animation::layers::paws_layer::FreePaws;
use catav_core::animation::layers::purr_layer::PurrTremble;
use catav_core::animation::layers::tail_layer::TailSway;
use catav_core::animation::layers::zzz_layer::Zzz;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::modes::common_strategies::NeutralPose;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_traits::{StatusText, UsesPose};
use catav_core::behavior::modes::mode_tree::{ModeSpec, ModeTree, ResolvedMode, Transition};
use catav_core::behavior::modes::priority::Priority;
use catav_core::behavior::modes::strategies::FrameRatePreference;
use catav_core::behavior::modes::r#trait::Trait;
use support::{TestAlways, is};

fn specs() -> Vec<ModeSpec> {
    vec![
        ModeSpec::new(Mode::CAT),
        ModeSpec::new(Mode::AWAKE)
            .with_parent(Mode::CAT)
            .with_traits(vec![
                Breathing {
                    scale: 2.0,
                    ..Breathing::standard()
                }
                .into(),
            ]),
        ModeSpec::new(Mode::TYPING)
            .with_parent(Mode::AWAKE)
            .with_traits(vec![Blinking::new(false).into()]),
        ModeSpec::new(Mode::IDLE).with_parent(Mode::AWAKE),
    ]
}

fn tree() -> ModeTree {
    ModeTree::new(
        specs(),
        vec![Transition::new(Mode::IDLE, TestAlways, Priority::FALLBACK)],
    )
}

#[test]
fn traits_inherit_per_key() {
    let t = tree();
    assert_eq!(t.resolved(Mode::TYPING).get::<Breathing>().scale, 2.0);
    assert!(!t.resolved(Mode::TYPING).get::<Blinking>().on);
    assert_eq!(t.resolved(Mode::IDLE).get::<Breathing>().scale, 2.0);
    assert!(t.resolved(Mode::IDLE).get::<Blinking>().on);
    assert_eq!(
        t.resolved(Mode::CAT).get::<Breathing>(),
        Breathing::standard()
    );
}

#[test]
fn unset_traits_use_their_standard() {
    let t = tree();
    let idle = t.resolved(Mode::IDLE);
    assert_eq!(idle.get::<Zzz>().after, None);
    assert_eq!(idle.get::<StatusText>().text, "Keeping you company");
    assert_eq!(idle.get::<FrameRatePreference>(), FrameRatePreference::CALM);
    assert!(is::<NeutralPose>(&*idle.get::<UsesPose>().strategy));
}

#[test]
fn duplicate_trait_in_one_spec_is_a_problem() {
    let twice = ModeSpec::new(Mode::CAT).with_traits(vec![
        Blinking::new(false).into(),
        Blinking::new(true).into(),
    ]);
    assert!(!ModeTree::problems(&[twice], &[]).is_empty());
    assert!(
        ModeTree::problems(
            &[ModeSpec::new(Mode::CAT).with_traits(vec![
                Blinking::new(false).into(),
                Breathing::standard().into()
            ])],
            &[]
        )
        .is_empty()
    );
}

/// Every animation trait of a mode, for comparing against the table of today's values.
#[derive(Clone, PartialEq, Debug)]
struct Animation {
    breathing: Breathing,
    ear_flicks: EarFlicks,
    blinking: Blinking,
    smoothing: Smoothing,
    free_paws: FreePaws,
    tail_sway: TailSway,
    zzz: Zzz,
    kneading: Kneading,
    purr_tremble: PurrTremble,
    anticipates_grab: AnticipatesGrab,
}

impl Animation {
    fn new() -> Animation {
        Animation {
            breathing: Breathing::standard(),
            ear_flicks: EarFlicks::new(false),
            blinking: Blinking::new(true),
            smoothing: Smoothing::standard(),
            free_paws: FreePaws::new(0.1),
            tail_sway: TailSway::new(0.11),
            zzz: Zzz::new(None),
            kneading: Kneading::new(None),
            purr_tremble: PurrTremble::new(false),
            anticipates_grab: AnticipatesGrab::new(true),
        }
    }

    fn of(r: &ResolvedMode) -> Animation {
        Animation {
            breathing: r.get(),
            ear_flicks: r.get(),
            blinking: r.get(),
            smoothing: r.get(),
            free_paws: r.get(),
            tail_sway: r.get(),
            zzz: r.get(),
            kneading: r.get(),
            purr_tremble: r.get(),
            anticipates_grab: r.get(),
        }
    }
}

#[test]
#[ignore = "needs sleep, petting (Task 8)"]
fn animation_traits_match_today() {
    let catalog = BehaviorCatalog::standard();
    let tree = &catalog.modes();
    let mut asleep = Animation::new();
    asleep.breathing = Breathing::new(1.25, 4.3, true);
    asleep.ear_flicks = EarFlicks::new(true);
    asleep.blinking = Blinking::new(false);
    asleep.smoothing = Smoothing::new(0.25, 0.35);
    asleep.free_paws = FreePaws::new(0.25);
    asleep.tail_sway = TailSway::new(0.04);
    asleep.zzz = Zzz::new(Some(1.2));
    asleep.anticipates_grab = AnticipatesGrab::new(false);
    let mut petting = Animation::new();
    petting.breathing = Breathing {
        scale: 1.3,
        ..Breathing::standard()
    };
    petting.purr_tremble = PurrTremble::new(true);
    petting.kneading = Kneading::new(Some(2.5));
    let mut covering = Animation::new();
    covering.blinking = Blinking::new(false);
    let mut dragged = Animation::new();
    dragged.anticipates_grab = AnticipatesGrab::new(false);
    assert_eq!(Animation::of(tree.resolved(Mode::ASLEEP)), asleep);
    assert_eq!(Animation::of(tree.resolved(Mode::PETTING)), petting);
    assert_eq!(Animation::of(tree.resolved(Mode::COVERING_EYES)), covering);
    assert_eq!(Animation::of(tree.resolved(Mode::DRAGGED)), dragged);
    for leaf in [Mode::IDLE, Mode::TYPING, Mode::DROWSY, Mode::BREAK_NUDGE] {
        assert_eq!(
            Animation::of(tree.resolved(leaf)),
            Animation::new(),
            "{leaf}"
        );
    }
}
