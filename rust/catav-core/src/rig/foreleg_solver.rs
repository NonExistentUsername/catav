//! `Rig/ForelegSolver.swift`.

use super::two_bone_ik::TwoBoneIK;
use crate::behavior::paw_planner::Paw;
use crate::geom::{Point, clamp};

/// Bone lengths of a foreleg in canvas units. The forearm is its full, un-foreshortened length;
/// near the body it is shortened to show it receding in depth.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ForelegRig {
    pub upper: f64,
    pub forearm: f64,
    pub wrist_to_paw: f64,
    pub min_foreshorten: f64,
    pub max_stretch: f64,
}

impl ForelegRig {
    pub const STANDARD: ForelegRig = ForelegRig {
        upper: 14.0,
        forearm: 30.0,
        wrist_to_paw: 5.0,
        min_foreshorten: 0.55,
        max_stretch: 1.12,
    };

    /// The farthest a paw centre can be from the shoulder.
    pub fn max_reach(&self) -> f64 {
        (self.upper + self.forearm) * self.max_stretch + self.wrist_to_paw
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ForelegSolution {
    pub elbow: Point,
    pub wrist: Point,
    pub paw: Point,
    /// 0.55...1: how much of the forearm's full length is visible (1 = reaching out, fully seen).
    pub forearm_scale: f64,
}

/// Shoulder, elbow, wrist, paw. The wrist sits `wrist_to_paw` behind the paw along the reach; the
/// forearm shortens with depth; two-bone IK bends the elbow outward.
pub struct ForelegSolver;

impl ForelegSolver {
    pub fn solve(shoulder: Point, paw: Point, side: Paw, rig: &ForelegRig) -> ForelegSolution {
        let mut dir = (paw - shoulder).normalized();
        if dir == Point::ZERO {
            dir = Point::new(0.0, 1.0);
        }
        let wrist_target = paw - dir * rig.wrist_to_paw;
        let d = wrist_target.distance(shoulder);
        let scale = clamp((d - rig.upper) / rig.forearm, rig.min_foreshorten, 1.0);
        let lower = rig.forearm * scale;
        let ik = TwoBoneIK::solve(
            shoulder,
            wrist_target,
            rig.upper,
            lower,
            side,
            rig.max_stretch,
        );
        let wrist = ik.paw;
        let paw_out = wrist + (wrist - shoulder).normalized() * rig.wrist_to_paw;
        ForelegSolution {
            elbow: ik.elbow,
            wrist,
            paw: if ik.stretch > 1.0 || wrist.distance(wrist_target) > 1e-6 {
                paw_out
            } else {
                paw
            },
            forearm_scale: scale,
        }
    }
}
