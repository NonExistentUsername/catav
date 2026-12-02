use catav_core::geom::Point;
use catav_core::behavior::paw_planner::Paw;
use catav_core::rig::spring::{Spring, SpringPoint, TailChain};
use catav_core::rig::two_bone_ik::TwoBoneIK;

const SHOULDER: Point = Point { x: 84.0, y: 104.0 };

#[test]
fn reachable_target_is_reached_exactly() {
    let target = Point::new(70.0, 128.0);
    let s = TwoBoneIK::solve(SHOULDER, target, 16.0, 17.0, Paw::Left, 1.6);
    assert!(s.paw.distance(target) < 0.001);
    assert_eq!(s.stretch, 1.0);
    assert!((s.elbow.distance(SHOULDER) - 16.0).abs() < 0.001);
    assert!((s.elbow.distance(s.paw) - 17.0).abs() < 0.001);
}

#[test]
fn unreachable_target_stretches_up_to_max() {
    let far = Point::new(10.0, 130.0);
    let s = TwoBoneIK::solve(SHOULDER, far, 16.0, 17.0, Paw::Left, 1.6);
    assert!(s.stretch <= 1.6 + 1e-9);
    assert!((s.stretch - 1.6).abs() < 1e-9);
    assert!((s.paw.distance(SHOULDER) - 33.0 * 1.6).abs() < 0.001);
    // paw lies on the shoulder->target line
    let dir = (far - SHOULDER).normalized();
    let pdir = (s.paw - SHOULDER).normalized();
    assert!((dir.x - pdir.x).abs() < 1e-6 && (dir.y - pdir.y).abs() < 1e-6);

    let near = Point::new(60.0, 140.0); // just beyond reach, within stretch
    let s2 = TwoBoneIK::solve(SHOULDER, near, 16.0, 17.0, Paw::Left, 1.6);
    assert!(s2.paw.distance(near) < 0.001);
    assert!(s2.stretch > 1.0 && s2.stretch < 1.6);
}

#[test]
fn left_arm_elbow_bends_left() {
    let target = Point::new(80.0, 128.0);
    let s = TwoBoneIK::solve(SHOULDER, target, 16.0, 17.0, Paw::Left, 1.6);
    assert!(s.elbow.x < (SHOULDER.x + s.paw.x) / 2.0);
}

#[test]
fn right_arm_elbow_bends_right() {
    let sh = Point::new(116.0, 104.0);
    let target = Point::new(120.0, 128.0);
    let s = TwoBoneIK::solve(sh, target, 16.0, 17.0, Paw::Right, 1.6);
    assert!(s.elbow.x > (sh.x + s.paw.x) / 2.0);
}

#[test]
fn target_at_shoulder_does_not_produce_nan() {
    let s = TwoBoneIK::solve(SHOULDER, SHOULDER, 16.0, 17.0, Paw::Left, 1.6);
    assert!(!s.paw.x.is_nan() && !s.paw.y.is_nan() && !s.elbow.x.is_nan() && !s.elbow.y.is_nan());
}

#[test]
fn spring_converges_without_overshoot() {
    let mut spring = Spring::new(0.0, Some(1.0), 0.1);
    let mut last = 0.0;
    for _ in 0..60 {
        // 0.6 s at 100 Hz = 6 half-lives
        spring.step(0.01);
        assert!(spring.value >= last - 1e-12);
        assert!(spring.value <= 1.0 + 1e-9);
        last = spring.value;
    }
    assert!(spring.value > 0.99);
}

#[test]
fn spring_point_moves_both_axes() {
    let mut p = SpringPoint::new(Point::ZERO, Some(Point::new(10.0, -10.0)), 0.05);
    for _ in 0..100 {
        p.step(0.01);
    }
    assert!(p.value().distance(Point::new(10.0, -10.0)) < 0.01);
}

#[test]
fn tail_tip_lags_base() {
    let mut tail = TailChain::new(7, 6.0);
    for _ in 0..200 {
        tail.step(0.0, 0.0, 0.01);
    }
    let before = tail.angles();
    for _ in 0..10 {
        tail.step(1.0, 0.0, 0.01); // 100 ms
    }
    let after = tail.angles();
    let base_move = (after[0] - before[0]).abs();
    let tip_move = (after[6] - before[6]).abs();
    assert!(base_move > tip_move);
    assert_eq!(tail.points(Point::ZERO).len(), 8);
}
