use catav_core::behavior::paw_planner::Paw;
use catav_core::geom::Point;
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

// Swift's `clipsMatchTodayOnStandardLayoutAndFollowAMovedFace` and `waveKneadAndStretchKeepTodaysPoints`
// need Activity.groom/wave/stretch and ClipSpec.knead (Tasks 5 and 8); they move there (PORTING.md).
