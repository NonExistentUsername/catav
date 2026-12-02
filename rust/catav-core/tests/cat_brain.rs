//! `CatKitTests/CatBrainTests.swift`.

use catav_core::behavior::activity::Activity;
use catav_core::behavior::activity_picker::ActivityPicker;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainConfig, BrainOutput, CatBrain};
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::key_mirror::PawCommand;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::paw_planner::Paw;
use catav_core::behavior::senses::stimulus::{
    ActivityReport, ActivityRequested, BedtimeChanged, DragBegan, DragEnded, KeyInput,
    NapRequested, PointerMoved, SecureInputChanged,
};
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};

fn brain(config: BrainConfig) -> CatBrain {
    CatBrain::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        config,
        42,
        0.0,
        BehaviorCatalog::standard(),
    )
}

fn default_brain() -> CatBrain {
    brain(BrainConfig::new())
}

fn down(code: KeyCode, chars: &str) -> KeyInput {
    let mut e = KeyEvent::new(KeyEventKind::Down, code, 0.0);
    e.characters = chars.to_string();
    KeyInput::from_event(&e)
}

/// Ticks every `step` seconds over [from, to] and returns all outputs.
fn run(b: &mut CatBrain, from: f64, to: f64, step: f64) -> Vec<BrainOutput> {
    let mut out: Vec<BrainOutput> = vec![];
    let mut t = from;
    while t <= to + 1e-9 {
        out.push(b.tick(t));
        t += step;
    }
    out
}

#[test]
fn typing_mode_within_window() {
    let mut b = default_brain();
    b.receive(&down(KeyCode::Q, "a"), 0.0);
    assert_eq!(b.tick(1.0).mode, Mode::TYPING);
    assert_eq!(b.tick(1.6).mode, Mode::IDLE);
}

#[test]
fn drowsy_then_asleep_with_defaults() {
    let mut b = default_brain();
    assert_eq!(
        run(&mut b, 0.0, 59.0, 0.5).last().map(|o| o.mode),
        Some(Mode::IDLE)
    );
    assert_eq!(b.tick(60.5).mode, Mode::DROWSY);
    assert_eq!(b.tick(119.0).mode, Mode::DROWSY);
    assert_eq!(b.tick(120.5).mode, Mode::ASLEEP);
}

#[test]
fn short_sleep_delay_drowsy_at_half() {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(30.0);
    let mut b = brain(c);
    assert_eq!(b.tick(14.0).mode, Mode::IDLE);
    assert_eq!(b.tick(15.5).mode, Mode::DROWSY);
    assert_eq!(b.tick(30.5).mode, Mode::ASLEEP);
}

#[test]
fn mouse_activity_keeps_awake() {
    let mut b = default_brain();
    let mut t = 0.0;
    while t < 300.0 {
        b.receive(
            &ActivityReport {
                since_any_input: 5.0,
                since_keyboard: 1000.0,
            },
            t,
        );
        assert_ne!(b.tick(t).mode, Mode::ASLEEP);
        t += 10.0;
    }
}

#[test]
fn bedtime_halves_timings() {
    let mut b = default_brain();
    b.receive(&BedtimeChanged { on: true }, 0.0);
    assert_eq!(b.tick(30.5).mode, Mode::DROWSY);
    assert_eq!(b.tick(60.5).mode, Mode::ASLEEP);
}

#[test]
fn key_while_asleep_startles_and_types() {
    let mut b = default_brain();
    run(&mut b, 0.0, 130.0, 0.5);
    assert_eq!(b.tick(130.1).mode, Mode::ASLEEP);
    b.receive(&down(KeyCode::Q, "a"), 130.2);
    let out = b.tick(130.3);
    assert!(out.gestures.contains(&Gesture::startle()));
    assert!(out.paw_commands.iter().any(|c| matches!(
        c,
        PawCommand::Press {
            paw: Paw::Left,
            code: KeyCode::Q,
            ..
        }
    )));
    assert_eq!(out.mode, Mode::TYPING);
}

#[test]
fn pointer_move_while_asleep_is_gentle_wake() {
    let mut b = default_brain();
    run(&mut b, 0.0, 130.0, 0.5);
    b.receive(
        &PointerMoved {
            point: Some(Point::new(10.0, 10.0)),
            over_cat: false,
        },
        130.0,
    );
    b.receive(
        &PointerMoved {
            point: Some(Point::new(40.0, 40.0)),
            over_cat: false,
        },
        130.2,
    );
    let out = b.tick(130.3);
    assert!(out.gestures.contains(&Gesture::gentle_wake()));
    assert!(!out.gestures.contains(&Gesture::startle()));
    assert_eq!(out.mode, Mode::IDLE);
}

#[test]
fn idle_actions_never_repeat_back_to_back() {
    let mut s = ActivityPicker::new(7, BehaviorCatalog::standard().activities().to_vec());
    let mut last: Option<Activity> = None;
    for i in 0..200 {
        let a = s.next(i % 3 == 0);
        assert_ne!(a, last);
        assert_ne!(a, Some(Activity::wave()));
        last = a;
    }
}

#[test]
fn idle_action_interval_within_bounds() {
    let mut s = ActivityPicker::new(9, BehaviorCatalog::standard().activities().to_vec());
    for _ in 0..1000 {
        let normal = s.interval(false);
        assert!((8.0..=25.0).contains(&normal));
        let night = s.interval(true);
        assert!((4.0..=12.5).contains(&night));
    }
}

#[test]
fn idle_actions_start_while_idle() {
    let mut b = default_brain();
    let outs = run(&mut b, 0.0, 55.0, 0.25);
    assert!(outs.iter().any(|o| o.started_activity.is_some()));
}

#[test]
fn stroke_gives_petting_and_purr() {
    let mut b = default_brain();
    let xs = [100.0, 110.0, 100.0, 110.0, 100.0];
    for (i, x) in xs.iter().enumerate() {
        b.receive(
            &PointerMoved {
                point: Some(Point::new(*x, 60.0)),
                over_cat: true,
            },
            5.0 + (i as f64) * 0.2,
        );
    }
    let out = b.tick(6.0);
    assert_eq!(out.mode, Mode::PETTING);
    assert!(out.purring);
}

#[test]
fn secure_input_with_recent_keyboard_covers_eyes() {
    let mut b = default_brain();
    b.receive(&SecureInputChanged { on: true }, 10.0);
    b.receive(
        &ActivityReport {
            since_any_input: 0.5,
            since_keyboard: 0.5,
        },
        10.0,
    );
    assert_eq!(b.tick(10.0).mode, Mode::COVERING_EYES);
}

#[test]
fn secure_input_with_quiet_keyboard_does_not_cover() {
    let mut b = default_brain();
    b.receive(&SecureInputChanged { on: true }, 10.0);
    b.receive(
        &ActivityReport {
            since_any_input: 4.0,
            since_keyboard: 4.0,
        },
        10.0,
    );
    assert_ne!(b.tick(10.0).mode, Mode::COVERING_EYES);
}

#[test]
fn asleep_beats_covering() {
    let mut b = default_brain();
    run(&mut b, 0.0, 130.0, 0.5);
    b.receive(&SecureInputChanged { on: true }, 130.5);
    b.receive(
        &ActivityReport {
            since_any_input: 300.0,
            since_keyboard: 300.0,
        },
        130.5,
    );
    assert_eq!(b.tick(130.5).mode, Mode::ASLEEP);
    b.receive(
        &ActivityReport {
            since_any_input: 0.2,
            since_keyboard: 0.2,
        },
        131.0,
    );
    let out = b.tick(131.0);
    assert!(out.gestures.contains(&Gesture::startle()));
    assert_eq!(out.mode, Mode::COVERING_EYES);
}

fn break_config() -> BrainConfig {
    let mut c = BrainConfig::new();
    c.set_break_reminder(Some(3000.0));
    c
}

#[test]
fn break_timer_keeps_running_while_carried() {
    // D1
    let mut c = BrainConfig::new();
    c.set_break_reminder(Some(3.0));
    let mut b = brain(c);
    for i in 1..=4 {
        let t = (i as f64) * 0.5;
        b.receive(&down(KeyCode::A, "a"), t);
        b.receive(&KeyInput::new(KeyEventKind::Up, KeyCode::A), t + 0.01);
        b.tick(t + 0.02);
    }
    b.tick(2.4);
    b.receive(&DragBegan, 2.4);
    let mut t = 2.5;
    while t <= 40.0 + 1e-9 {
        b.tick(t);
        t += 0.1;
    }
    b.receive(&DragEnded, 40.0);
    assert_ne!(b.tick(40.1).mode, Mode::BREAK_NUDGE);
}

#[test]
fn break_nudge_after_fifty_minutes_continuous() {
    let mut b = brain(break_config());
    let mut t = 0.0;
    let mut nudged = false;
    while t <= 3100.0 {
        if (t as i64) % 90 == 0 {
            b.receive(&down(KeyCode::A, "a"), t);
        }
        if b.tick(t).mode == Mode::BREAK_NUDGE {
            nudged = true;
            assert!(t >= 3000.0);
        }
        t += 1.0;
    }
    assert!(nudged);
}

#[test]
fn break_nudge_ends_after_thirty_seconds() {
    let mut b = brain(break_config());
    let mut t = 0.0;
    let mut start: Option<f64> = None;
    let mut end: Option<f64> = None;
    while t <= 3200.0 {
        if (t as i64) % 20 == 0 {
            b.receive(&down(KeyCode::A, "a"), t);
        }
        let m = b.tick(t).mode;
        if m == Mode::BREAK_NUDGE && start.is_none() {
            start = Some(t);
        }
        if let Some(s) = start
            && end.is_none()
            && m != Mode::BREAK_NUDGE
        {
            end = Some(t);
            assert!(t - s <= 31.0);
        }
        t += 1.0;
    }
    assert!(start.is_some() && end.is_some());
}

#[test]
fn break_nudge_resets_after_two_minute_gap() {
    let mut b = brain(break_config());
    let mut t = 0.0;
    let mut nudged = false;
    while t <= 3480.0 {
        let typing = t <= 2400.0 || t >= 2580.0;
        if typing && (t as i64) % 90 == 0 {
            b.receive(&down(KeyCode::A, "a"), t);
        }
        if b.tick(t).mode == Mode::BREAK_NUDGE {
            nudged = true;
        }
        t += 1.0;
    }
    assert!(!nudged);
}

#[test]
fn delete_spree_gives_ears_flat_only_when_reactions_enabled() {
    for enabled in [true, false] {
        let mut c = BrainConfig::new();
        c.set_reactions_enabled(enabled);
        let mut b = brain(c);
        let mut gestures: Vec<Gesture> = vec![];
        for i in 0..6 {
            let t = 1.0 + (i as f64) * 0.3;
            b.receive(&down(KeyCode::DELETE, "\u{7f}"), t);
            gestures.extend(b.tick(t + 0.01).gestures);
        }
        assert_eq!(gestures.contains(&Gesture::ears_flat()), enabled);
    }
}

#[test]
fn return_gives_enter_tap() {
    let mut b = default_brain();
    b.receive(&down(KeyCode::RETURN, "\r"), 1.0);
    let out = b.tick(1.01);
    assert!(out.gestures.contains(&Gesture::enter_tap()));
    assert!(out.paw_commands.iter().any(|c| matches!(
        c,
        PawCommand::Press {
            is_return: true,
            code: KeyCode::RETURN,
            ..
        }
    )));
}

#[test]
fn modifier_up_releases_held_paw() {
    let mut b = default_brain();
    b.receive(
        &KeyInput::new(
            KeyEventKind::FlagsChanged { is_down: true },
            KeyCode::COMMAND,
        ),
        1.0,
    );
    b.tick(1.01);
    b.receive(
        &KeyInput::new(
            KeyEventKind::FlagsChanged { is_down: false },
            KeyCode::COMMAND,
        ),
        1.2,
    );
    let out = b.tick(1.21);
    assert!(out.paw_commands.contains(&PawCommand::Release {
        paw: Paw::Left,
        code: KeyCode::COMMAND
    }));
}

#[test]
fn paused_mirroring_emits_no_paw_commands() {
    let mut c = BrainConfig::new();
    c.mirroring_paused = true;
    let mut b = brain(c);
    b.receive(&down(KeyCode::Q, "a"), 1.0);
    assert!(b.tick(1.01).paw_commands.is_empty());
}

#[test]
fn large_time_jump_goes_straight_to_asleep_without_action_burst() {
    let mut b = default_brain();
    let first = b.tick(0.0);
    let second = b.tick(10_000.0);
    assert_eq!(first.mode, Mode::IDLE);
    assert_eq!(second.mode, Mode::ASLEEP);
    assert!(second.started_activity.is_none());
    let third = b.tick(10_000.5);
    assert!(third.started_activity.is_none());
}

#[test]
fn one_shots_are_emitted_once() {
    let mut b = default_brain();
    b.receive(&down(KeyCode::RETURN, "\r"), 1.0);
    assert!(!b.tick(1.01).paw_commands.is_empty());
    let again = b.tick(1.02);
    assert!(again.paw_commands.is_empty());
    assert!(again.gestures.is_empty());
}

#[test]
fn force_wave_plays_wave() {
    let mut b = default_brain();
    b.tick(1.0);
    b.receive(
        &ActivityRequested {
            activity: Activity::wave(),
        },
        1.0,
    );
    assert_eq!(b.tick(1.1).started_activity, Some(Activity::wave()));
}

#[test]
fn nap_now_sleeps_until_input() {
    let mut b = default_brain();
    b.tick(1.0);
    b.receive(&NapRequested, 1.0);
    assert_eq!(b.tick(1.5).mode, Mode::ASLEEP);
    b.receive(&down(KeyCode::A, "a"), 2.0);
    assert_eq!(b.tick(2.1).mode, Mode::TYPING);
}

#[test]
fn drag_overrides_and_lands() {
    let mut b = default_brain();
    b.receive(&DragBegan, 0.0);
    assert_eq!(b.tick(1.0).mode, Mode::DRAGGED);
    b.receive(&DragEnded, 1.0);
    let out = b.tick(2.0);
    assert_ne!(out.mode, Mode::DRAGGED);
    assert!(out.gestures.contains(&Gesture::landing()));
}
