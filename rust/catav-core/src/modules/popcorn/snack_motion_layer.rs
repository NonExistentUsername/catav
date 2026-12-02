//! `Modules/Popcorn/SnackMotionLayer.swift`.

use super::popcorn_fact::Popcorn;
use crate::animation::animation_layer::{
    AnimationContext, AnimationFrame, AnimationLayer, ClipEvent, LayerSpec,
};
use crate::animation::clips::ClipID;
use crate::animation::layers::props_layer::PropsLayer;
use crate::behavior::activity::Activity;
use crate::behavior::props::PropID;
use crate::math::min;

/// A snack cup's own motion, shared by the popcorn bucket and the tea mug: during a refill it
/// drops behind the keyboard and pops back up full; during a bite or sip the paw holds a piece (or
/// the mug).
#[derive(Clone, Debug)]
pub(crate) struct SnackMotionLayer {
    prop: PropID,
    bite: ClipID,
    refill: ClipID,
    /// The marker at which the cup loses a piece (popcorn: the paw takes it; tea: the sip).
    consumed_at: &'static str,
    /// The marker at which the paw lets go (popcorn: eaten; tea: the mug is back down).
    released_at: &'static str,

    refill_start: f64,
    /// A bite or sip is under way and the cup still shows the piece it will lose.
    piece_in_cup: bool,
    /// The paw holds something (from the clip's "grab" to its release marker).
    holding: bool,
    /// The refill's cup is still out of sight with the empty heap (until its "bottom").
    empty_cup: bool,
}

impl SnackMotionLayer {
    /// How far the refill drops the cup (out of sight behind the keyboard).
    pub(crate) const REFILL_DROP: f64 = 42.0;
    /// How far into the refill (0…1) the cup is out of sight; matches the clip's "bottom" marker.
    const BOTTOM: f64 = 0.45;

    fn new(
        prop: PropID,
        bite: ClipID,
        refill: ClipID,
        consumed_at: &'static str,
        released_at: &'static str,
    ) -> SnackMotionLayer {
        SnackMotionLayer {
            prop,
            bite,
            refill,
            consumed_at,
            released_at,
            refill_start: -f64::INFINITY,
            piece_in_cup: false,
            holding: false,
            empty_cup: false,
        }
    }

    pub(crate) fn popcorn() -> LayerSpec {
        LayerSpec::new("popcornMotion", |_, _| {
            Box::new(SnackMotionLayer::new(
                PropID::POPCORN_BUCKET,
                Activity::eat_popcorn().clip,
                Activity::refill_popcorn().clip,
                "grab",
                "eat",
            ))
        })
    }

    pub(crate) fn tea() -> LayerSpec {
        LayerSpec::new("teaMotion", |_, _| {
            Box::new(SnackMotionLayer::new(
                PropID::TEA_MUG,
                Activity::sip_tea().clip,
                Activity::refill_tea().clip,
                "eat",
                "down",
            ))
        })
    }

    /// 0 → 1 → 0 over the refill: down fast, a short pause out of sight, back up with a small
    /// bounce.
    pub(crate) fn refill_curve(r: f64, bounce: bool) -> f64 {
        if r < 0.3 {
            let u = r / 0.3;
            u * u
        } else if r < 0.5 {
            1.0
        } else {
            let u = (r - 0.5) / 0.5;
            1.0 - (if bounce {
                PropsLayer::overshoot(u)
            } else {
                PropsLayer::ease_out(u)
            })
        }
    }
}

impl AnimationLayer for SnackMotionLayer {
    fn clip_event(&mut self, event: &ClipEvent, ctx: &mut AnimationContext) {
        match event {
            ClipEvent::Started(id) if *id == self.bite => self.piece_in_cup = true,
            ClipEvent::Marker(id, name) if *id == self.bite => {
                if name == "grab" {
                    self.holding = true;
                }
                if name == self.consumed_at {
                    self.piece_in_cup = false;
                }
                if name == self.released_at {
                    self.holding = false;
                }
            }
            ClipEvent::Ended { clip, .. } if *clip == self.bite => {
                self.piece_in_cup = false;
                self.holding = false;
            }
            ClipEvent::Started(id) if *id == self.refill => {
                self.refill_start = ctx.now;
                self.empty_cup = true;
            }
            // A cut refill keeps dropping: see `apply`.
            ClipEvent::Marker(id, name) if *id == self.refill && name == "bottom" => {
                self.empty_cup = false;
            }
            _ => {}
        }
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let Some(i) = frame.pose.props.iter().position(|p| p.id == self.prop) else {
            return;
        };
        let mut p = frame.pose.props[i].clone();
        let r = (ctx.now - self.refill_start) / 1.0;
        if (0.0..1.0).contains(&r) {
            p.drop += Self::REFILL_DROP * Self::refill_curve(r, !ctx.reduce_motion);
        }
        if r >= Self::BOTTOM {
            // the cup's own curve reaches the bottom even if the clip was cut
            self.empty_cup = false;
        }
        if self.empty_cup {
            // it goes down empty and comes back full
            p.fill = 0.0;
        }
        if self.piece_in_cup {
            p.fill = min(1.0, p.fill + 1.0 / Popcorn::CAPACITY as f64);
        }
        // a cup that's going away is set down first
        p.holding = self.holding && p.leaving == 0.0;
        frame.pose.props[i] = p;
    }
}
