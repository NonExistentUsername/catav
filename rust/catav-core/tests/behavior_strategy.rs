//! `CatKitTests/BehaviorStrategyTests.swift`.

mod support;

use catav_core::animation::animation_layer::PawPair;
use catav_core::animation::clips::ClipID;
use catav_core::animation::pose::Pose;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::activity_picker::ActivityPicker;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, CatBrain};
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::key_mirror::PawCommand;
use catav_core::behavior::modes::brain_facts::{ActivityClock, BrainFacts};
use catav_core::behavior::modes::common_strategies::{
    FollowPointer, HoldOffActivities, LookAtLastKey, LookAtUser, LookNowhere, NoLifecycle,
    PausedActivities, SpontaneousActivities,
};
use catav_core::behavior::modes::conditions::{
    Always, IsDragged, KeyedRecently, SecureInputWatched,
};
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::mode_traits::{
    Purrs, ShowsFocus, StatusText, UsesActivities, UsesGaze, UsesLifecycle, UsesPose,
};
use catav_core::behavior::modes::priority::Priority;
use catav_core::behavior::modes::strategies::{
    ActivityStrategy, AnimationLifecycle, BrainEffect, Condition, FrameRatePreference,
    ModeLifecycle, PoseContext,
};
use catav_core::behavior::senses::keyboard_projection::KeyboardProjection;
use catav_core::behavior::senses::projection::Projection;
use catav_core::behavior::senses::requests_projection::RequestsProjection;
use catav_core::behavior::senses::stimulus::{ActivityRequested, KeyInput, NapRequested};
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_core::modules::break_reminders::break_conditions::BreakDue;
use catav_core::modules::petting::petting_conditions::StrokeLingers;
use catav_core::modules::sleep::asleep_mode::AsleepLifecycle;
use catav_core::modules::sleep::sleep_conditions::{IdleBeyondDrowsyDelay, SleepDue};
use std::any::Any;
use support::events::GoldenScenarios;
use support::is;
use support::test_cat::TestCat;

fn facts(change: impl FnOnce(&mut BrainFacts)) -> BrainFacts {
    let mut f = BrainFacts::new(BrainConfig::new(), 0.0);
    change(&mut f);
    f
}

fn default_facts() -> BrainFacts {
    facts(|_| {})
}

fn standard_picker(seed: u64) -> ActivityPicker {
    ActivityPicker::new(seed, BehaviorCatalog::standard().activities().to_vec())
}

// MARK: Transitions

#[test]
fn standard_table_order() {
    let catalog = BehaviorCatalog::standard();
    let table = catalog.modes().transitions();
    let targets = [
        Mode::DRAGGED,
        Mode::ASLEEP,
        Mode::COVERING_EYES,
        Mode::ASLEEP,
        Mode::PETTING,
        Mode::BREAK_NUDGE,
        Mode::DOZING_AT_KEYS,
        Mode::TYPING,
        Mode::NEW_YEARS_EVE,
        Mode::WATCHING_VIDEO,
        Mode::ROUTINE,
        Mode::ASLEEP,
        Mode::BATTERY_FLAT,
        Mode::LISTENING_WITH_HEADPHONES,
        Mode::LISTENING,
        Mode::DROWSY,
        Mode::BATTERY_LOW,
        Mode::IDLE,
    ];
    assert_eq!(table.iter().map(|t| t.to).collect::<Vec<_>>(), targets);
    assert_eq!(
        table[1].from.iter().copied().collect::<Vec<_>>(),
        [Mode::ASLEEP]
    );
    assert_eq!(
        table[6].from,
        [Mode::TYPING, Mode::DOZING_AT_KEYS].into_iter().collect()
    );
    assert!(table.iter().enumerate().all(|(i, t)| i == 1
        || i == 6
        || t.from.iter().copied().collect::<Vec<_>>() == [Mode::CAT]));
    // Ranked: each in its band, numbered by the tree (the order above is what matters).
    let bands = [
        Priority::PHYSICAL,
        Priority::SAFETY,
        Priority::SAFETY,
        Priority::COMMAND,
        Priority::ATTENTION,
        Priority::WELLBEING,
        Priority::WORK,
        Priority::WORK,
        Priority::REST,
        Priority::REST,
        Priority::REST,
        Priority::REST,
        Priority::AMBIENT,
        Priority::AMBIENT,
        Priority::AMBIENT,
        Priority::AMBIENT,
        Priority::AMBIENT,
        Priority::FALLBACK,
    ];
    assert_eq!(
        table
            .iter()
            .map(|t| t.rank.as_ref().map(|r| r.band))
            .collect::<Vec<_>>(),
        bands.iter().map(|b| Some(*b)).collect::<Vec<_>>()
    );
    assert!(table.windows(2).all(|w| w[0].priority > w[1].priority));
}

#[test]
fn nap_beats_a_break_nudge() {
    let mut cat = TestCat::with(
        BehaviorCatalog::standard(),
        GoldenScenarios::config(|c| c.set_break_reminder(Some(3.0))),
        30.0,
        false,
    );
    cat.r#type(&"a".repeat(12), 0.5, 0.5);
    cat.run(7.0);
    assert_eq!(cat.mode(), Mode::BREAK_NUDGE);
    cat.nap(7.5);
    cat.run(8.0);
    assert_eq!(cat.mode(), Mode::ASLEEP);
}

#[test]
fn requests_tick_expires_a_nap_after_a_key() {
    let mut f = facts(|f| {
        f.nap_at = Some(5.0);
        f.last_key_at = 6.0;
    });
    RequestsProjection.tick(&mut f, 7.0);
    assert_eq!(f.nap_at, None);
    assert!(!SleepDue.holds(&f, 7.0));
    let mut napping = facts(|f| f.nap_at = Some(5.0));
    RequestsProjection.tick(&mut napping, 7.0);
    assert_eq!(napping.nap_at, Some(5.0));
    assert!(SleepDue.holds(&napping, 7.0));
}

#[test]
fn conditions_are_pure() {
    let f = facts(|f| {
        f.nap_at = Some(1.0);
        f.dragged = true;
        f.last_key_at = 0.5;
    });
    for t in BehaviorCatalog::standard().modes().transitions() {
        assert_eq!(t.when.holds(&f, 3.0), t.when.holds(&f, 3.0));
    }
}

#[test]
fn sleep_due_honours_bedtime_scaling() {
    let f = facts(|f| f.bedtime = true);
    assert!(!SleepDue.holds(&f, 59.9));
    assert!(SleepDue.holds(&f, 60.0));
    let awake = default_facts();
    assert!(!SleepDue.holds(&awake, 119.9));
    assert!(SleepDue.holds(&awake, 120.0));
}

#[test]
fn drowsy_delay_is_capped_at_sixty_seconds() {
    let f = facts(|f| f.config.set_sleep_delay(300.0));
    assert!(!IdleBeyondDrowsyDelay.holds(&f, 59.9));
    assert!(IdleBeyondDrowsyDelay.holds(&f, 60.0));
    let short = facts(|f| {
        f.config.set_sleep_delay(40.0);
        f.bedtime = true;
    });
    assert!(!IdleBeyondDrowsyDelay.holds(&short, 9.9));
    assert!(IdleBeyondDrowsyDelay.holds(&short, 10.0));
}

#[test]
fn break_due_follows_the_keyboard_tick() {
    let mut f = facts(|f| {
        f.config.set_break_reminder(Some(3.0));
        f.breaks.session_start = Some(0.0);
        f.last_key_at = 3.5;
    });
    KeyboardProjection.tick(&mut f, 3.5);
    assert!(BreakDue.holds(&f, 3.5));
    KeyboardProjection.tick(&mut f, 20.0);
    assert!(BreakDue.holds(&f, 20.0));
    KeyboardProjection.tick(&mut f, 40.0);
    assert!(!BreakDue.holds(&f, 40.0));
    assert!(f.breaks.session_start.is_none() && f.breaks.nudge_start.is_none());
    let mut off = facts(|f| {
        f.breaks.session_start = Some(0.0);
        f.last_key_at = 3.5;
    });
    KeyboardProjection.tick(&mut off, 3.5);
    assert!(!BreakDue.holds(&off, 3.5));
}

#[test]
fn simple_guards_read_their_facts() {
    let f = facts(|f| {
        f.dragged = true;
        f.secure_on = true;
        f.last_keyboard_at = 1.0;
        f.petting_until = 2.0;
        f.last_key_at = 1.0;
    });
    assert!(IsDragged.holds(&f, 1.0));
    assert!(SecureInputWatched.holds(&f, 3.9) && !SecureInputWatched.holds(&f, 4.0));
    assert!(StrokeLingers.holds(&f, 1.9) && !StrokeLingers.holds(&f, 2.0));
    assert!(KeyedRecently.holds(&f, 2.4) && !KeyedRecently.holds(&f, 2.5));
    assert!(Always.holds(&f, 0.0));
}

// MARK: Brain strategies

#[test]
fn asleep_entry_cancels_and_releases() {
    let mut f = default_facts();
    assert_eq!(
        AsleepLifecycle.did_enter(Mode::DROWSY, &mut f, 9.0),
        [
            BrainEffect::CancelCurrentActivity,
            BrainEffect::ReleaseAllHolds
        ]
    );
    assert_eq!(f.asleep_since, Some(9.0));
}

#[test]
fn asleep_exit_chooses_startle_after_a_key() {
    let mut f = facts(|f| {
        f.asleep_since = Some(10.0);
        f.last_key_at = 12.0;
    });
    assert_eq!(
        AsleepLifecycle.will_exit(Mode::TYPING, &mut f, 13.0),
        [
            BrainEffect::GestureFirst(Gesture::startle()),
            BrainEffect::RescheduleActivities
        ]
    );
    assert_eq!(f.asleep_since, None);
}

#[test]
fn asleep_exit_is_gentle_without_keys() {
    let mut f = facts(|f| {
        f.asleep_since = Some(10.0);
        f.last_key_at = 2.0;
    });
    assert_eq!(
        AsleepLifecycle.will_exit(Mode::IDLE, &mut f, 13.0),
        [
            BrainEffect::GestureFirst(Gesture::gentle_wake()),
            BrainEffect::RescheduleActivities
        ]
    );
}

#[test]
fn forced_non_wave_wakes_to_idle() {
    let mut f = facts(|f| f.asleep_since = Some(3.0));
    assert_eq!(AsleepLifecycle.redirect(&Activity::wave(), &mut f), None);
    assert_eq!(f.asleep_since, Some(3.0));
    assert_eq!(
        AsleepLifecycle.redirect(&Activity::groom(), &mut f),
        Some(Mode::IDLE)
    );
    assert_eq!(f.asleep_since, None);
    let mut g = default_facts();
    assert_eq!(NoLifecycle.redirect(&Activity::groom(), &mut g), None);
}

#[test]
fn spontaneous_idle_actions_respect_the_clock() {
    let mut clock = ActivityClock::new(5.0);
    let mut picker = standard_picker(1);
    let s = SpontaneousActivities::new(false);
    let f = default_facts();
    let early = s.tick(&mut clock, &mut picker, &f, 4.0);
    assert!(early.is_none());
    let a = s
        .tick(&mut clock, &mut picker, &f, 5.0)
        .expect("an activity starts when due");
    assert_eq!(clock.activity_until, 5.0 + a.duration);
    assert!(clock.next_activity_at > clock.activity_until);
    let again = s.tick(&mut clock, &mut picker, &f, 5.1);
    assert!(again.is_none()); // still playing
}

#[test]
fn hold_off_pushes_next_action_out() {
    let mut clock = ActivityClock::new(2.0);
    let mut picker = standard_picker(1);
    let f = default_facts();
    let held = HoldOffActivities::new(true).tick(&mut clock, &mut picker, &f, 3.0);
    assert!(held.is_none());
    assert_eq!(clock.next_activity_at, 7.0);
    clock.next_activity_at = 10.0;
    HoldOffActivities::new(false).tick(&mut clock, &mut picker, &f, 3.0);
    assert_eq!(clock.next_activity_at, 10.0);
    clock.next_activity_at = 2.0;
    let paused = PausedActivities.tick(&mut clock, &mut picker, &f, 3.0);
    assert!(paused.is_none());
    assert_eq!(clock.next_activity_at, 2.0);
}

fn describe(s: &dyn ActivityStrategy) -> String {
    let any: &dyn Any = s;
    if let Some(h) = any.downcast_ref::<HoldOffActivities>() {
        if h.cancels_current {
            "holdOff+cancel"
        } else {
            "holdOff"
        }
        .to_string()
    } else if let Some(p) = any.downcast_ref::<SpontaneousActivities>() {
        if p.always_sleepy {
            "spontaneous+sleepy"
        } else {
            "spontaneous"
        }
        .to_string()
    } else if any.is::<PausedActivities>() {
        "paused".to_string()
    } else {
        "another strategy".to_string()
    }
}

/// One row of Swift's expected table: the mode, its gaze type, its idle-action strategy, purrs,
/// focus and its lifecycle type.
struct Expected {
    mode: Mode,
    gaze: fn(&dyn Any) -> bool,
    idle: &'static str,
    purrs: bool,
    focus: bool,
    lifecycle: fn(&dyn Any) -> bool,
}

#[test]
fn resolved_brain_strategies_match_today() {
    let catalog = BehaviorCatalog::standard();
    let tree = catalog.modes();
    let row = |mode, gaze, idle, purrs, focus, lifecycle| Expected {
        mode,
        gaze,
        idle,
        purrs,
        focus,
        lifecycle,
    };
    let expected = [
        row(
            Mode::TYPING,
            is::<LookAtLastKey>,
            "holdOff+cancel",
            false,
            true,
            is::<NoLifecycle>,
        ),
        row(
            Mode::IDLE,
            is::<FollowPointer>,
            "spontaneous",
            false,
            false,
            is::<NoLifecycle>,
        ),
        row(
            Mode::DROWSY,
            is::<FollowPointer>,
            "spontaneous+sleepy",
            false,
            false,
            is::<NoLifecycle>,
        ),
        row(
            Mode::ASLEEP,
            is::<LookNowhere>,
            "holdOff",
            false,
            false,
            is::<AsleepLifecycle>,
        ),
        row(
            Mode::PETTING,
            is::<LookAtUser>,
            "paused",
            true,
            false,
            is::<NoLifecycle>,
        ),
        row(
            Mode::COVERING_EYES,
            is::<LookNowhere>,
            "holdOff+cancel",
            false,
            false,
            is::<NoLifecycle>,
        ),
        row(
            Mode::BREAK_NUDGE,
            is::<LookAtUser>,
            "holdOff",
            false,
            false,
            is::<NoLifecycle>,
        ),
        row(
            Mode::DRAGGED,
            is::<LookNowhere>,
            "holdOff+cancel",
            false,
            false,
            is::<NoLifecycle>,
        ),
    ];
    for e in expected {
        let r = tree.resolved(e.mode);
        assert!((e.gaze)(&*r.get::<UsesGaze>().strategy), "{} gaze", e.mode);
        let activities = r.get::<UsesActivities>().strategy;
        assert_eq!(describe(&*activities), e.idle, "{} idle actions", e.mode);
        assert_eq!(
            activities.cancels_current_activity(),
            e.idle.ends_with("+cancel"),
            "{} cancels",
            e.mode
        );
        assert!(
            r.get::<Purrs>().on == e.purrs && r.get::<ShowsFocus>().on == e.focus,
            "{} flags",
            e.mode
        );
        assert!(
            (e.lifecycle)(&*r.get::<UsesLifecycle>().strategy),
            "{} lifecycle",
            e.mode
        );
    }
}

// MARK: Same-tick interactions (Review Focus 1)

fn standard_brain(config: BrainConfig) -> CatBrain {
    CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        config,
        42,
        0.0,
        BehaviorCatalog::standard(),
    )
}

#[test]
fn fall_asleep_and_forced_wave_same_tick() {
    let mut config = BrainConfig::new();
    config.set_sleep_delay(6.0);
    let mut brain = standard_brain(config);
    let mut shift = KeyInput::new(
        KeyEventKind::FlagsChanged { is_down: true },
        KeyCode::LEFT_SHIFT,
    );
    shift.modifiers = ModifierSet::SHIFT;
    brain.receive(&shift, 0.0);
    brain.receive(
        &ActivityRequested {
            activity: Activity::wave(),
        },
        0.0,
    );
    let out = brain.tick(6.0);
    assert_eq!(out.mode, Mode::ASLEEP);
    assert_eq!(out.started_activity, Some(Activity::wave()));
    assert!(out.paw_commands.iter().any(|c| matches!(
        c,
        PawCommand::Release {
            code: KeyCode::LEFT_SHIFT,
            ..
        }
    )));
    assert!(
        !out.gestures.contains(&Gesture::startle())
            && !out.gestures.contains(&Gesture::gentle_wake())
    );
}

#[test]
fn forced_action_while_napping_wakes_to_idle_without_reaction() {
    let mut brain = standard_brain(BrainConfig::new());
    brain.receive(&NapRequested, 1.0);
    assert_eq!(brain.tick(1.0).mode, Mode::ASLEEP);
    assert_eq!(brain.tick(2.0).mode, Mode::ASLEEP);
    brain.receive(
        &ActivityRequested {
            activity: Activity::groom(),
        },
        2.0,
    );
    let out = brain.tick(2.1);
    assert_eq!(out.mode, Mode::IDLE);
    assert_eq!(out.started_activity, Some(Activity::groom()));
    assert!(out.gestures.is_empty());
}

// MARK: Animator strategies

/// Today's `basePose()` values, written out per leaf (now = 1.25 s).
fn expected_pose(mode: Mode, in_zone: bool) -> (Pose, PawPair<Option<Point>>) {
    let l = CatLayout::standard();
    let mut b = Pose::new(&l);
    let mut paws = PawPair::new(Some(l.rest_paw_l), Some(l.rest_paw_r));
    match mode.name() {
        "typing" => {
            b.ear_l = -0.08;
            b.ear_r = -0.08;
            b.pupil = 0.4;
            b.head_offset.dy = 1.0;
            if in_zone {
                b.ear_l = -0.2;
                b.ear_r = -0.2;
                b.pupil = 0.18;
                b.whiskers = -0.1;
                b.lid_tilt = -0.08;
                b.eye_open = 0.9;
            }
        }
        "drowsy" => {
            b.eye_open = 0.55;
            b.lid_tilt = 0.18;
            b.head_offset.dy = 2.5;
            b.ear_l = 0.15;
            b.ear_r = 0.15;
            b.pupil = 0.55;
        }
        "asleep" => {
            b.eye_open = 0.0;
            b.head_offset.dy = 13.0;
            b.head_tilt = -0.12;
            b.body_squash = 0.3;
            b.body_lift = 2.0;
            b.ear_l = 0.32;
            b.ear_r = 0.28;
            b.tail_base = -0.55;
            b.tail_curl = 0.7;
            b.pupil = 0.6;
            b.tail_tuck = 1.0;
            paws = PawPair::new(
                Some(l.rest_paw_l + Point::new(6.0, -1.0)),
                Some(l.rest_paw_r + Point::new(-6.0, 0.0)),
            );
        }
        "petting" => {
            b.eye_open = 0.3;
            b.eye_smile = 0.8;
            b.ear_l = 0.12;
            b.ear_r = 0.12;
            b.pupil = 0.7;
            b.head_tilt = 0.08;
        }
        "coveringEyes" => {
            b.eye_open = 0.0;
            b.head_offset.dy = 5.0;
            b.shoulder_lift = -8.0;
            b.cover_eyes = 1.0;
            b.ear_l = 0.38;
            b.ear_r = 0.38;
            b.whiskers = 0.2;
            b.paw_scale = 1.25;
            b.head_tilt = 0.03 * (2.0 * std::f64::consts::PI * 1.25 / 5.0).sin();
            paws = PawPair::new(
                Some(l.eye_l + Point::new(1.0, 5.0)),
                Some(l.eye_r + Point::new(-1.0, 5.0)),
            );
        }
        "breakNudge" => {
            b.eye_open = 1.12;
            b.pupil = 0.85;
            b.ear_l = -0.15;
            b.ear_r = -0.15;
        }
        "dragged" => {
            b.eye_open = 1.2;
            b.pupil = 0.95;
            b.ear_l = 0.35;
            b.ear_r = 0.35;
            b.body_lift = -3.0;
            b.tail_base = 1.45;
            b.tail_curl = 0.3;
            b.whiskers = 0.2;
            paws = PawPair::new(
                Some(l.shoulder_l + Point::new(-3.0, 24.0)),
                Some(l.shoulder_r + Point::new(3.0, 24.0)),
            );
        }
        _ => {}
    }
    (b, paws)
}

const LEAVES: [Mode; 8] = [
    Mode::TYPING,
    Mode::IDLE,
    Mode::DROWSY,
    Mode::ASLEEP,
    Mode::PETTING,
    Mode::COVERING_EYES,
    Mode::BREAK_NUDGE,
    Mode::DRAGGED,
];

#[test]
fn poses_match_today_for_every_leaf() {
    let catalog = BehaviorCatalog::standard();
    for zone in [false, true] {
        for leaf in LEAVES {
            let ctx = PoseContext::new(CatLayout::standard(), 1.25, zone);
            let got = catalog
                .modes()
                .resolved(leaf)
                .get::<UsesPose>()
                .strategy
                .base_pose(&ctx);
            let want = expected_pose(leaf, zone);
            assert_eq!(got.0, want.0, "{leaf} pose (inZone {zone})");
            assert_eq!(got.1, want.1, "{leaf} paws");
        }
    }
    let zone = catalog
        .modes()
        .resolved(Mode::TYPING)
        .get::<UsesPose>()
        .strategy
        .base_pose(&PoseContext::new(CatLayout::standard(), 0.0, true))
        .0;
    assert!(zone.pupil == 0.18 && zone.eye_open == 0.9);
}

#[test]
fn animation_lifecycles_match_today() {
    let catalog = BehaviorCatalog::standard();
    let tree = catalog.modes();
    for leaf in [Mode::TYPING, Mode::COVERING_EYES, Mode::DRAGGED] {
        assert_eq!(
            tree.resolved(leaf).get::<AnimationLifecycle>(),
            AnimationLifecycle::new(true, None, vec![]),
            "{leaf}"
        );
    }
    assert_eq!(
        tree.resolved(Mode::ASLEEP).get::<AnimationLifecycle>(),
        AnimationLifecycle::new(true, Some(ClipID::SETTLE_TO_SLEEP), vec![])
    );
    assert_eq!(
        tree.resolved(Mode::BREAK_NUDGE).get::<AnimationLifecycle>(),
        AnimationLifecycle::new(true, Some(ClipID::BIG_STRETCH), vec![])
    );
    assert_eq!(
        tree.resolved(Mode::PETTING).get::<AnimationLifecycle>(),
        AnimationLifecycle::new(false, None, vec![ClipID::KNEAD])
    );
    for leaf in [Mode::IDLE, Mode::DROWSY] {
        assert_eq!(
            tree.resolved(leaf).get::<AnimationLifecycle>(),
            AnimationLifecycle::default(),
            "{leaf}"
        );
    }
}

// MARK: View and menu

#[test]
fn frame_rates_match_today() {
    let catalog = BehaviorCatalog::standard();
    let tree = catalog.modes();
    let expected = [
        (Mode::ASLEEP, FrameRatePreference::new(8.0, 12.0, 10.0)),
        (Mode::TYPING, FrameRatePreference::new(30.0, 60.0, 60.0)),
        (Mode::PETTING, FrameRatePreference::new(30.0, 60.0, 60.0)),
        (Mode::DRAGGED, FrameRatePreference::new(30.0, 60.0, 60.0)),
        (
            Mode::COVERING_EYES,
            FrameRatePreference::new(30.0, 60.0, 60.0),
        ),
        (Mode::IDLE, FrameRatePreference::new(20.0, 60.0, 30.0)),
        (Mode::DROWSY, FrameRatePreference::new(20.0, 60.0, 30.0)),
        (
            Mode::BREAK_NUDGE,
            FrameRatePreference::new(20.0, 60.0, 30.0),
        ),
    ];
    for (leaf, rate) in expected {
        assert_eq!(
            tree.resolved(leaf).get::<FrameRatePreference>(),
            rate,
            "{leaf}"
        );
    }
}

#[test]
fn status_texts_match_today() {
    let catalog = BehaviorCatalog::standard();
    let tree = catalog.modes();
    let expected = [
        (Mode::TYPING, "Typing with you"),
        (Mode::IDLE, "Keeping you company"),
        (Mode::DROWSY, "Getting sleepy"),
        (Mode::ASLEEP, "Napping"),
        (Mode::PETTING, "Purring"),
        (Mode::COVERING_EYES, "Not looking"),
        (Mode::BREAK_NUDGE, "Time for a stretch"),
        (Mode::DRAGGED, "Being carried"),
    ];
    for (leaf, text) in expected {
        assert_eq!(tree.resolved(leaf).get::<StatusText>().text, text, "{leaf}");
    }
}
