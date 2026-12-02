//! Extra checks for the leaf types of Task 3 that no Swift test names directly.

use catav_core::animation::clips::{Clip, ClipAnchors, ClipKey, ClipSpec, PoseChannel};
use catav_core::animation::pose::Pose;
use catav_core::geom::Point;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::layout::CatLayout;

#[test]
fn over_cat_is_head_or_back() {
    let l = CatLayout::standard();
    assert!(l.is_over_cat(Point::new(100.0, 50.0))); // head
    assert!(l.is_over_cat(Point::new(100.0, 100.0))); // back
    assert!(!l.is_over_cat(Point::new(10.0, 10.0)));
    assert!(!l.is_over_cat(Point::new(100.0, 114.0))); // below the back rect (max edge excluded)
}

#[test]
fn produces_character_rules() {
    let mut e = KeyEvent::new(KeyEventKind::Down, KeyCode::A, 0.0);
    assert!(!e.produces_character()); // no characters
    e.characters = "a".into();
    assert!(e.produces_character());
    e.modifiers = ModifierSet::COMMAND;
    assert!(!e.produces_character());
    e.modifiers = ModifierSet::SHIFT | ModifierSet::CAPS_LOCK;
    assert!(e.produces_character());
    e.characters = "\r".into();
    assert!(!e.produces_character());
    e.characters = "\u{F700}".into();
    assert!(!e.produces_character());
    e.characters = "a".into();
    e.kind = KeyEventKind::Up;
    assert!(!e.produces_character());
}

#[test]
fn demo_keys_map_letters_space_and_return() {
    assert_eq!(DemoKeys::code('A'), Some(KeyCode::A));
    assert_eq!(DemoKeys::code('a'), Some(KeyCode::A));
    assert_eq!(DemoKeys::code(' '), Some(KeyCode::SPACE));
    assert_eq!(DemoKeys::code('\n'), Some(KeyCode::RETURN));
    assert_eq!(DemoKeys::code('7'), Some(KeyCode::SEVEN));
    assert_eq!(DemoKeys::code('!'), None);
}

#[test]
fn clip_samples_interpolate_and_follow_the_layout() {
    let spec = ClipSpec::new("test", false, |a: &ClipAnchors| {
        Clip::new(
            1.0,
            vec![
                ClipKey::new(0.0, &[(PoseChannel::BodyLift, 0.0)]).paw_l(a.paw_l(89.0, 113.5)),
                ClipKey::new(1.0, &[(PoseChannel::BodyLift, 4.0)]).paw_l(a.paw_l(89.0, 108.5)),
            ],
        )
    });
    let c = spec.clip();
    assert_eq!(c.id().name(), "test");
    let mid = c.sample(0.5);
    assert_eq!(mid.values[&PoseChannel::BodyLift], 2.0);
    assert!(mid.paw_l.unwrap().distance(Point::new(89.0, 111.0)) < 1e-9);
    assert_eq!(c.sample(0.0).paw_l, Some(Point::new(89.0, 113.5)));
    let mut moved = CatLayout::standard();
    moved.rest_paw_l = moved.rest_paw_l + Point::new(6.0, 4.0);
    assert_eq!(
        spec.clip_for(&moved).sample(0.0).paw_l,
        Some(Point::new(95.0, 117.5))
    );
}

#[test]
fn looping_clip_wraps() {
    let c = Clip::new(
        0.9,
        vec![
            ClipKey::new(0.0, &[(PoseChannel::BodyLift, 0.0)]),
            ClipKey::new(0.9, &[(PoseChannel::BodyLift, 1.0)]),
        ],
    )
    .looping();
    assert_eq!(c.sample(0.9 + 0.0).values[&PoseChannel::BodyLift], 0.0);
}

#[test]
fn stretch_clip_keeps_todays_peak_point() {
    // Swift's `waveKneadAndStretchKeepTodaysPoints` (`tests/foreleg.rs`) on the builder itself, plus
    // the slow-blink variant Break reminders' `bigStretch` plays.
    let a = ClipAnchors::new(&CatLayout::standard());
    let c = Clip::stretch_clip(2.8, false, &a);
    assert!(
        c.sample(2.8 * 0.48)
            .paw_r
            .unwrap()
            .distance(Point::new(122.0, 128.0))
            < 0.001
    );
    let blink = Clip::stretch_clip(2.8, true, &a);
    assert!((blink.duration - 5.6).abs() < 1e-9);
}

#[test]
fn pose_lerp_blends_channels_paws_and_switches_discrete_fields_at_half() {
    let mut a = Pose::sitting();
    let mut b = Pose::sitting();
    b.body_lean = 10.0;
    b.head_offset.dx = 4.0;
    b.gaze.dy = -1.0;
    b.paw_l.target = Point::new(0.0, 0.0);
    b.zzz = true;
    a.tail_angles = vec![0.0, 1.0];
    b.tail_angles = vec![2.0, 3.0];
    let m = Pose::lerp(&a, &b, 0.5);
    assert_eq!(m.body_lean, 5.0);
    assert_eq!(m.head_offset.dx, 2.0);
    assert_eq!(m.gaze.dy, -0.5);
    assert_eq!(m.paw_l.target, Point::new(44.5, 55.25));
    assert_eq!(m.tail_angles, vec![1.0, 2.0]);
    assert!(m.zzz); // t < 0.5 is false at exactly 0.5, so b's value
    assert_eq!(Pose::SCALAR_CHANNELS.len(), 25);
}
