//! `Animation/Layers/ModePoseLayer.swift`.

use crate::animation::animation_layer::{AnimationContext, AnimationFrame, AnimationLayer};
use crate::animation::pose::{Pose, ScalarChannel};
use crate::behavior::modes::mode_traits::UsesPose;
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::modes::strategies::PoseContext;
use crate::behavior::modes::r#trait::Trait;
use crate::layout::CatLayout;
use crate::math::max;
use crate::rig::spring::Spring;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Smoothing {
    pub eye_half_life: f64,
    pub body_half_life: f64,
}

impl Smoothing {
    pub const fn new(eye_half_life: f64, body_half_life: f64) -> Smoothing {
        Smoothing {
            eye_half_life,
            body_half_life,
        }
    }
}

impl Trait for Smoothing {
    /// Swift's defaults: `eyeHalfLife: 0.07, bodyHalfLife: 0.14`.
    fn standard() -> Smoothing {
        Smoothing::new(0.07, 0.14)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AnticipatesGrab {
    pub on: bool,
}

impl AnticipatesGrab {
    pub const fn new(on: bool) -> AnticipatesGrab {
        AnticipatesGrab { on }
    }
}

impl Trait for AnticipatesGrab {
    fn standard() -> AnticipatesGrab {
        AnticipatesGrab::new(true)
    }
}

/// One of `Pose::SCALAR_CHANNELS` the mode pose smooths.
#[derive(Clone, Copy)]
struct Smoothed {
    channel: ScalarChannel,
    /// The eyes (`eye_open`, `pupil`) follow `Smoothing::eye_half_life`; the rest the body's.
    is_eye: bool,
}

/// Whether `channel` is the key path `field` reads (Swift compares `WritableKeyPath`s).
fn is(channel: &ScalarChannel, field: fn(&Pose) -> f64) -> bool {
    const PROBE: f64 = -12_345.678;
    let mut p = Pose::sitting();
    (channel.set)(&mut p, PROBE);
    field(&p) == PROBE
}

/// `Pose::SCALAR_CHANNELS` without breath and gaze (their own layers drive them), in order.
fn smoothed_channels() -> Vec<Smoothed> {
    Pose::SCALAR_CHANNELS
        .iter()
        .filter(|k| !is(k, |p| p.breath) && !is(k, |p| p.gaze.dx) && !is(k, |p| p.gaze.dy))
        .map(|k| Smoothed {
            channel: *k,
            is_eye: is(k, |p| p.eye_open) || is(k, |p| p.pupil),
        })
        .collect()
}

/// The mode's resting pose, smoothed by springs; also where free paws rest (`frame.rest_paws`).
#[derive(Clone)]
pub struct ModePoseLayer {
    channels: Vec<Smoothed>,
    smooth: Vec<Spring>,
    pose: UsesPose,
    smoothing: Smoothing,
    anticipates_grab: AnticipatesGrab,
}

impl ModePoseLayer {
    pub fn new(layout: &CatLayout) -> ModePoseLayer {
        let base = Pose::new(layout);
        let channels = smoothed_channels();
        let smooth = channels
            .iter()
            .map(|k| Spring::new((k.channel.get)(&base), None, 0.14))
            .collect();
        ModePoseLayer {
            channels,
            smooth,
            pose: UsesPose::standard(),
            smoothing: Smoothing::standard(),
            anticipates_grab: AnticipatesGrab::standard(),
        }
    }
}

impl AnimationLayer for ModePoseLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.pose = mode.get::<UsesPose>();
        self.smoothing = mode.get::<Smoothing>();
        self.anticipates_grab = mode.get::<AnticipatesGrab>();
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let (mut base, free_paws) =
            self.pose
                .strategy
                .base_pose(&PoseContext::new(ctx.layout, ctx.now, ctx.in_zone));
        if ctx.anticipating_grab && self.anticipates_grab.on {
            base.ear_l -= 0.3;
            base.ear_r -= 0.3;
            base.eye_open = max(base.eye_open, 1.1);
            base.pupil = max(base.pupil, 0.7);
        }
        for (i, k) in self.channels.iter().enumerate() {
            let s = &mut self.smooth[i];
            s.half_life = if k.is_eye {
                self.smoothing.eye_half_life
            } else {
                self.smoothing.body_half_life
            };
            s.target = (k.channel.get)(&base);
            s.step(ctx.dt);
            (k.channel.set)(&mut frame.pose, s.value);
        }
        frame.rest_paws = free_paws;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smooths_every_scalar_channel_but_breath_and_gaze() {
        let channels = smoothed_channels();
        assert_eq!(channels.len(), Pose::SCALAR_CHANNELS.len() - 3);
        let mut p = Pose::sitting();
        for (i, k) in channels.iter().enumerate() {
            (k.channel.set)(&mut p, 100.0 + i as f64);
        }
        assert_eq!((p.breath, p.gaze.dx, p.gaze.dy), (0.0, 0.0, 0.0));
        assert_eq!((p.body_lean, p.duck), (100.0, 100.0 + 21.0));
        let eyes: Vec<usize> = (0..channels.len())
            .filter(|&i| channels[i].is_eye)
            .collect();
        assert_eq!(eyes.len(), 2);
        assert_eq!(p.eye_open, 100.0 + eyes[0] as f64);
        assert_eq!(p.pupil, 100.0 + eyes[1] as f64);
    }
}
