//! `Animation/Layers/PropsLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::behavior::cat_brain::BrainOutput;
use crate::behavior::props::{PropID, PropState};
use crate::math::{max, min};
use std::collections::BTreeMap;

/// How a prop looks this frame.
#[derive(Clone, PartialEq, Debug)]
pub struct PropPose {
    pub id: PropID,
    pub fill: f64,
    /// 0 ... 1, with a little overshoot as it pops in.
    pub shown: f64,
    /// Canvas units downward (slides behind the keyboard).
    pub drop: f64,
    /// The cat holds a piece of it in a paw (drawn by the prop's paw parts).
    pub holding: bool,
    /// 0 ... 1 while the prop goes away.
    pub leaving: f64,
    /// The animation time, for props that move by themselves (steam, lights, snow).
    pub clock: f64,
    /// Which look the drawing shows (`Prop.variant`).
    pub variant: i64,
}

impl PropPose {
    /// Swift's initializer with `holding: false, leaving: 0, clock: 0, variant: 0` defaulted.
    pub fn new(id: PropID, fill: f64, shown: f64, drop: f64) -> PropPose {
        PropPose {
            id,
            fill,
            shown,
            drop,
            holding: false,
            leaving: 0.0,
            clock: 0.0,
            variant: 0,
        }
    }
}

/// When a prop appeared or started leaving, with what it showed then.
#[derive(Clone, Copy, Debug)]
struct Shown {
    since: f64,
    fill: f64,
    variant: i64,
}

/// Props pop in when the brain says they're there and slide away when it stops saying so.
/// Generic: feature-specific prop motion belongs to the feature's own layer, after this one.
#[derive(Clone, Debug, Default)]
pub struct PropsLayer {
    wanted: Vec<PropState>,
    appeared: BTreeMap<PropID, Shown>,
    leaving: BTreeMap<PropID, Shown>,
}

impl PropsLayer {
    pub const POP_IN: f64 = 0.25;
    pub const SLIDE_AWAY: f64 = 0.35;
    /// Far enough to sink a prop of the popcorn bucket's height behind the keyboard's top edge.
    pub const SLIDE_DISTANCE: f64 = 42.0;

    /// Ease-out to 1, no overshoot (Reduce Motion).
    pub fn ease_out(u: f64) -> f64 {
        let x = min(1.0, max(0.0, u));
        1.0 - (1.0 - x) * (1.0 - x)
    }

    /// Ease-out with a small overshoot, settling at 1.
    pub fn overshoot(u: f64) -> f64 {
        let rising = u < 1.0;
        if !rising {
            return 1.0;
        }
        let x = max(0.0, u) - 1.0;
        1.0 + 2.2 * x * x * x + 1.2 * x * x
    }
}

impl AnimationLayer for PropsLayer {
    fn receive(&mut self, output: &BrainOutput, _ctx: &mut AnimationContext) {
        self.wanted = output.props.clone();
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        if self.wanted.is_empty() && self.appeared.is_empty() && self.leaving.is_empty() {
            return;
        }
        let t = ctx.now;
        let mut poses: Vec<PropPose> = vec![];
        for p in &self.wanted {
            self.leaving.remove(&p.id);
            let since = self.appeared.get(&p.id).map(|a| a.since).unwrap_or(t);
            self.appeared.insert(
                p.id,
                Shown {
                    since,
                    fill: p.fill,
                    variant: p.variant,
                },
            );
            let u = (t - since) / Self::POP_IN;
            let mut pose = PropPose::new(
                p.id,
                p.fill,
                if ctx.reduce_motion {
                    Self::ease_out(u)
                } else {
                    Self::overshoot(u)
                },
                0.0,
            );
            pose.clock = t;
            pose.variant = p.variant;
            poses.push(pose);
        }
        let gone: Vec<(PropID, Shown)> = self
            .appeared
            .iter()
            .filter(|(id, _)| !self.wanted.iter().any(|w| w.id == **id))
            .map(|(id, a)| (*id, *a))
            .collect();
        for (id, a) in gone {
            self.appeared.remove(&id);
            self.leaving.insert(
                id,
                Shown {
                    since: t,
                    fill: a.fill,
                    variant: a.variant,
                },
            );
        }
        let leaving: Vec<(PropID, Shown)> = self.leaving.iter().map(|(id, l)| (*id, *l)).collect();
        for (id, l) in leaving {
            let u = (t - l.since) / Self::SLIDE_AWAY;
            if u >= 1.0 {
                self.leaving.remove(&id);
                continue;
            }
            let mut pose = PropPose::new(id, l.fill, 1.0, 0.0);
            pose.leaving = u;
            pose.clock = t;
            pose.variant = l.variant;
            poses.push(pose);
        }
        frame.pose.props = poses;
    }
}
