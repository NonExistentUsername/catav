//! `CatKitTests/AnimatorTests.swift`.

mod support;

use catav_core::animation::cat_animator::CatAnimator;
use catav_core::animation::pose::Pose;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::{BrainOutput, Gaze};
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::key_mirror::PawCommand;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::paw_planner::Paw;
use catav_core::geom::{Point, Vector};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_core::math::max;
use support::standard_activity;

const DT: f64 = 1.0 / 120.0;

fn geometry() -> KeyboardGeometry {
    KeyboardGeometry::make(PhysicalLayout::Ansi)
}

fn layout() -> CatLayout {
    CatLayout::standard()
}

fn animator() -> CatAnimator {
    CatAnimator::new(layout(), geometry(), BehaviorCatalog::standard())
}

fn output(
    mode: Mode,
    commands: Vec<PawCommand>,
    gestures: Vec<Gesture>,
    activity: Option<Activity>,
    gaze: Gaze,
) -> BrainOutput {
    BrainOutput {
        mode,
        started_activity: activity,
        gestures,
        paw_commands: commands,
        gaze,
        in_zone: false,
        purring: mode == Mode::PETTING,
        decisions: vec![],
        props: vec![],
    }
}

/// `output(mode)`.
fn plain(mode: Mode) -> BrainOutput {
    output(mode, vec![], vec![], None, Gaze::None)
}

/// `output(mode, commands: commands)`.
fn commanding(mode: Mode, commands: Vec<PawCommand>) -> BrainOutput {
    output(mode, commands, vec![], None, Gaze::None)
}

fn press(paw: Paw, target: Point, hold: bool, code: KeyCode) -> PawCommand {
    PawCommand::Press {
        paw,
        target,
        hold,
        is_return: false,
        code,
    }
}

/// Where a paw lands on `code`: the key's center x, a quarter unit below its top edge.
fn key_target(code: KeyCode) -> Point {
    let cap = geometry().cap(code).unwrap();
    Point::new(cap.rect.mid_x(), cap.rect.min_y() + 0.25)
}

fn q_target() -> Point {
    key_target(KeyCode::Q)
}

fn count(keys: &[KeyCode], code: KeyCode) -> usize {
    keys.iter().filter(|&&k| k == code).count()
}

#[test]
fn paw_reaches_key_within_90ms() {
    let mut a = animator();
    for i in 0..60 {
        a.step(&plain(Mode::IDLE), DT, (i as f64) * DT); // settle
    }
    let t0 = 0.5;
    let mut landed = 0;
    let mut pose = a.step(
        &commanding(
            Mode::TYPING,
            vec![press(Paw::Left, q_target(), false, KeyCode::Q)],
        ),
        DT,
        t0,
    );
    landed += count(a.landed_keys(), KeyCode::Q);
    let mut t = t0;
    while t < t0 + 0.09 - 1e-9 {
        t += DT;
        pose = a.step(&plain(Mode::TYPING), DT, t);
        landed += count(a.landed_keys(), KeyCode::Q);
    }
    let goal = layout().canvas_point(q_target(), &geometry());
    assert!(pose.paw_l.target.distance(goal) < 1.0);
    assert_eq!(landed, 1);
}

#[test]
fn retarget_mid_flight_starts_from_current_position() {
    let mut a = animator();
    for i in 0..60 {
        a.step(&plain(Mode::IDLE), DT, (i as f64) * DT);
    }
    let a_target = key_target(KeyCode::A);
    let mut t = 0.5;
    let mut last = a
        .step(
            &commanding(
                Mode::TYPING,
                vec![press(Paw::Left, q_target(), false, KeyCode::Q)],
            ),
            DT,
            t,
        )
        .paw_l
        .target;
    for _ in 0..4 {
        t += DT;
        last = a.step(&plain(Mode::TYPING), DT, t).paw_l.target;
    }
    t += DT;
    let after = a
        .step(
            &commanding(
                Mode::TYPING,
                vec![press(Paw::Left, a_target, false, KeyCode::A)],
            ),
            DT,
            t,
        )
        .paw_l
        .target;
    assert!(after.distance(last) < 6.0);
}

#[test]
fn key_stays_visibly_down_at_least_50ms() {
    let mut a = animator();
    let mut t = 0.0;
    a.step(
        &commanding(
            Mode::TYPING,
            vec![
                press(Paw::Left, q_target(), false, KeyCode::Q),
                PawCommand::Release {
                    paw: Paw::Left,
                    code: KeyCode::Q,
                },
            ],
        ),
        DT,
        t,
    );
    let mut down_frames: Vec<f64> = vec![];
    for _ in 0..60 {
        t += DT;
        a.step(&plain(Mode::TYPING), DT, t);
        if a.pressed_keys().contains(&KeyCode::Q) {
            down_frames.push(t);
        }
    }
    let span =
        down_frames.last().copied().unwrap_or(0.0) - down_frames.first().copied().unwrap_or(0.0);
    assert!(span >= 0.05 - DT);
    assert!(!a.pressed_keys().contains(&KeyCode::Q));
}

#[test]
fn held_modifier_stays_down_until_release() {
    let mut a = animator();
    let mut t = 0.0;
    let target = key_target(KeyCode::COMMAND);
    a.step(
        &commanding(
            Mode::TYPING,
            vec![press(Paw::Left, target, true, KeyCode::COMMAND)],
        ),
        DT,
        t,
    );
    for _ in 0..120 {
        t += DT;
        a.step(&plain(Mode::TYPING), DT, t);
    }
    assert!(a.pressed_keys().contains(&KeyCode::COMMAND));
    a.step(
        &commanding(
            Mode::TYPING,
            vec![PawCommand::Release {
                paw: Paw::Left,
                code: KeyCode::COMMAND,
            }],
        ),
        DT,
        t + DT,
    );
    a.step(&plain(Mode::TYPING), DT, t + 0.1);
    assert!(!a.pressed_keys().contains(&KeyCode::COMMAND));
}

#[test]
#[ignore = "needs sleep (Task 8)"]
fn asleep_pose_has_closed_eyes_and_zzz() {
    let mut a = animator();
    let mut pose = Pose::sitting();
    let mut t = 0.0;
    for _ in 0..240 {
        t += DT;
        pose = a.step(&plain(Mode::ASLEEP), DT, t);
    }
    assert!(pose.eye_open < 0.05);
    assert!(pose.zzz);
}

#[test]
fn covering_puts_paws_over_eyes() {
    let mut a = animator();
    let mut pose = Pose::sitting();
    let mut t = 0.0;
    for _ in 0..180 {
        t += DT;
        pose = a.step(&plain(Mode::COVERING_EYES), DT, t);
    }
    let eye_l = layout().eye_l + pose.head_offset;
    let eye_r = layout().eye_r + pose.head_offset;
    assert!(pose.paw_l.target.distance(eye_l) < 8.0);
    assert!(pose.paw_r.target.distance(eye_r) < 8.0);
}

#[test]
fn reduce_motion_halves_breathing() {
    let max_breath = |reduce: bool| -> f64 {
        let mut a = animator();
        a.reduce_motion = reduce;
        let mut m = 0.0;
        let mut t = 0.0;
        for _ in 0..(120 * 6) {
            t += DT;
            m = max(m, a.step(&plain(Mode::IDLE), DT, t).breath.abs());
        }
        m
    };
    assert!(max_breath(true) / max_breath(false) <= 0.55);
}

#[test]
fn pose_blend_is_linear() {
    let mut a = Pose::sitting();
    let mut b = Pose::sitting();
    a.eye_open = 0.0;
    b.eye_open = 1.0;
    a.head_offset = Vector::new(0.0, 0.0);
    b.head_offset = Vector::new(4.0, -2.0);
    let m = Pose::lerp(&a, &b, 0.5);
    assert!((m.eye_open - 0.5).abs() < 1e-9);
    assert!((m.head_offset.dx - 2.0).abs() < 1e-9 && (m.head_offset.dy + 1.0).abs() < 1e-9);
}

#[test]
fn clips_have_monotonic_keys() {
    for spec in BehaviorCatalog::standard().clips().values() {
        let clip = spec.clip();
        assert!(!clip.keys.is_empty());
        for i in 1..clip.keys.len() {
            assert!(clip.keys[i].t > clip.keys[i - 1].t);
        }
        assert!(clip.keys.first().unwrap().t >= 0.0);
        assert!(clip.keys.last().unwrap().t <= clip.duration + 1e-9);
    }
}

#[test]
#[ignore = "needs idleLife (Task 8)"]
fn idle_action_clip_changes_pose() {
    let mut a = animator();
    let mut t = 0.0;
    let yawn = standard_activity("yawn");
    a.step(
        &output(Mode::IDLE, vec![], vec![], Some(yawn), Gaze::None),
        DT,
        t,
    );
    let mut max_mouth = 0.0;
    for _ in 0..(120 * 3) {
        t += DT;
        max_mouth = max(max_mouth, a.step(&plain(Mode::IDLE), DT, t).mouth_open);
    }
    assert!(max_mouth > 0.8);
}

#[test]
fn paw_positions_are_reachable() {
    // Even the far bottom-left key must never produce a NaN or an arm longer than max stretch.
    let mut a = animator();
    let fn_cap = geometry().cap(KeyCode::FUNCTION).unwrap();
    let mut t = 0.0;
    let mut pose = a.step(
        &commanding(
            Mode::TYPING,
            vec![press(
                Paw::Left,
                Point::new(fn_cap.rect.mid_x(), fn_cap.rect.mid_y()),
                false,
                KeyCode::FUNCTION,
            )],
        ),
        DT,
        t,
    );
    for _ in 0..30 {
        t += DT;
        pose = a.step(&plain(Mode::TYPING), DT, t);
    }
    let reach = layout().foreleg.max_reach();
    assert!(!pose.paw_l.target.x.is_nan());
    assert!(pose.paw_l.target.distance(pose.paw_l.shoulder) <= reach + 0.01);
}

#[test]
fn paw_lifts_off_the_key_between_taps_and_settles() {
    let mut a = animator();
    let mut t = 0.0;
    fn run(a: &mut CatAnimator, t: &mut f64, o: &BrainOutput, end: f64) -> Pose {
        let mut p = a.pose().clone();
        while *t < end - 1e-9 {
            *t += DT;
            p = a.step(o, DT, *t);
        }
        p
    }
    run(&mut a, &mut t, &plain(Mode::IDLE), 0.5);
    t += DT;
    a.step(
        &commanding(
            Mode::TYPING,
            vec![press(Paw::Left, q_target(), false, KeyCode::Q)],
        ),
        DT,
        t,
    );
    let end = t + 0.09;
    let landed = run(&mut a, &mut t, &plain(Mode::TYPING), end).paw_l.target; // just landed on the key
    let end = t + 0.25;
    let hovering = run(&mut a, &mut t, &plain(Mode::TYPING), end).paw_l.target; // between taps
    assert!(landed.y - hovering.y > 3.0 && (landed.x - hovering.x).abs() < 0.5);
    let end = t + 1.5;
    let settled = run(&mut a, &mut t, &plain(Mode::IDLE), end).paw_l.target; // typing stopped
    assert!(settled.distance(layout().rest_paw_l) < 2.0);
}
