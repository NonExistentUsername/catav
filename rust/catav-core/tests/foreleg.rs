//! `CatKitTests/ForelegTests.swift`.

use catav_core::animation::clips::ClipSpec;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::paw_planner::Paw;
use catav_core::geom::Point;
use catav_core::layout::CatLayout;
use catav_core::math::{max, min};
use catav_core::rig::foreleg_solver::{ForelegRig, ForelegSolver};

const SH: Point = Point { x: 84.0, y: 102.0 };

#[test]
fn paw_is_reached_and_wrist_sits_behind_it() {
    let rig = ForelegRig::STANDARD;
    let s = ForelegSolver::solve(SH, Point::new(70.0, 135.0), Paw::Left, &rig);
    assert!(s.paw.distance(Point::new(70.0, 135.0)) < 0.01);
    assert!((s.wrist.distance(s.paw) - rig.wrist_to_paw).abs() < 0.01);
}

#[test]
fn forearm_foreshortens_near_the_body_and_extends_when_reaching() {
    let rig = ForelegRig::STANDARD;
    let rest = ForelegSolver::solve(SH, Point::new(89.0, 110.5), Paw::Left, &rig);
    let far = ForelegSolver::solve(SH, Point::new(40.0, 140.0), Paw::Left, &rig);
    assert!(rest.forearm_scale >= 0.55 && rest.forearm_scale < 0.7);
    assert!(far.forearm_scale > 0.95 && far.forearm_scale <= 1.0);
}

#[test]
fn elbow_bends_outward() {
    let rig = ForelegRig::STANDARD;
    let l = ForelegSolver::solve(SH, Point::new(86.0, 120.0), Paw::Left, &rig);
    let r = ForelegSolver::solve(
        Point::new(116.0, 102.0),
        Point::new(114.0, 120.0),
        Paw::Right,
        &rig,
    );
    assert!(l.elbow.x < min(SH.x, l.wrist.x) && r.elbow.x > max(116.0, r.wrist.x));
}

#[test]
fn clips_match_today_on_standard_layout_and_follow_a_moved_face() {
    let std = Activity::groom()
        .clip_spec
        .clip_for(&CatLayout::standard())
        .sample(0.95);
    assert!(std.paw_r.unwrap().distance(Point::new(104.0, 83.5)) < 0.001); // today's golden value
    let mut moved = CatLayout::standard();
    moved.mouth = moved.mouth + Point::new(6.0, 4.0);
    let m = Activity::groom().clip_spec.clip_for(&moved).sample(0.95);
    assert!(m.paw_r.unwrap().distance(Point::new(110.0, 87.5)) < 0.001);
}

// Beyond the brief: other clips keep today's points on the standard layout.
#[test]
fn wave_knead_and_stretch_keep_todays_points() {
    assert!(
        Activity::wave()
            .clip_spec
            .clip()
            .sample(0.35)
            .paw_r
            .unwrap()
            .distance(Point::new(139.0, 66.0))
            < 0.001
    );
    assert!(
        ClipSpec::knead()
            .clip()
            .sample(0.0)
            .paw_l
            .unwrap()
            .distance(Point::new(89.0, 113.5))
            < 0.001
    );
    assert!(
        Activity::stretch()
            .clip_spec
            .clip()
            .sample(2.8 * 0.48)
            .paw_r
            .unwrap()
            .distance(Point::new(122.0, 128.0))
            < 0.001
    );
}
