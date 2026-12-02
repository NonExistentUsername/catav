//! `Rig/TwoBoneIK.swift`.

use crate::behavior::paw_planner::Paw;
use crate::geom::{Point, clamp};
use crate::math::{max, min};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct ArmSolution {
    pub elbow: Point,
    pub paw: Point,
    /// 1 when the target is within natural reach; >1 when the limb stretched (cartoon squash & stretch).
    pub stretch: f64,
}

/// Analytic two-bone inverse kinematics in a y-down canvas.
pub struct TwoBoneIK;

impl TwoBoneIK {
    /// Solves an arm from `shoulder` toward `target`. The elbow bends toward `side`'s outside
    /// (left arms toward -x). Targets beyond reach stretch both bones uniformly up to `max_stretch`.
    pub fn solve(
        shoulder: Point,
        target: Point,
        upper: f64,
        lower: f64,
        side: Paw,
        max_stretch: f64,
    ) -> ArmSolution {
        let mut delta = target - shoulder;
        let mut d = delta.length();
        if d < 1e-6 {
            // degenerate: hang straight down
            delta = Point::new(0.0, 1.0);
            d = 1e-6;
        }
        let dir = delta.normalized();
        let reach = upper + lower;

        if d >= reach {
            let stretch = min(d / reach, max_stretch);
            return ArmSolution {
                elbow: shoulder + dir * (upper * stretch),
                paw: shoulder + dir * (reach * stretch),
                stretch,
            };
        }

        // Too close to fold: clamp to the minimum distance the two bones can make.
        let min_reach = (upper - lower).abs() + 1e-6;
        let dd = max(d, min_reach);
        let cos_a = clamp(
            (upper * upper + dd * dd - lower * lower) / (2.0 * upper * dd),
            -1.0,
            1.0,
        );
        let a = cos_a.acos();
        let normal = Point::new(-dir.y, dir.x);
        let sign: f64 = if normal.x.abs() > 1e-6 {
            if (side == Paw::Left) == (normal.x < 0.0) {
                1.0
            } else {
                -1.0
            }
        } else if normal.y > 0.0 {
            1.0 // horizontal reach: elbow drops
        } else {
            -1.0
        };
        let elbow = shoulder + dir * (upper * a.cos()) + normal * (upper * a.sin() * sign);
        let paw = shoulder + dir * dd;
        ArmSolution {
            elbow,
            paw,
            stretch: 1.0,
        }
    }
}
