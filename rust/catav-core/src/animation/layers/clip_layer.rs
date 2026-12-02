//! `Animation/Layers/ClipLayer.swift`.

use crate::animation::animation_layer::{
    AnimationContext, AnimationFrame, AnimationLayer, ClipEvent, PawPair,
};
use crate::animation::clips::{Clip, ClipID, ClipSample, ClipSpec, PoseChannel};
use crate::animation::pose::Pose;
use crate::behavior::cat_brain::BrainOutput;
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::modes::strategies::AnimationLifecycle;
use crate::behavior::modes::r#trait::Trait;
use crate::behavior::paw_planner::Paw;
use crate::geom::Point;
use crate::math::min;
use crate::random::Random;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Kneading {
    pub after: Option<f64>,
}

impl Kneading {
    pub const fn new(after: Option<f64>) -> Kneading {
        Kneading { after }
    }
}

impl Trait for Kneading {
    fn standard() -> Kneading {
        Kneading::new(None)
    }
}

#[derive(Clone, Debug)]
struct ActiveClip {
    clip: Clip,
    start: f64,
    mirror: bool,
    /// Started by an activity: cleared when a busier mode begins.
    from_activity: bool,
    /// Elapsed time at the last frame, to see which markers playback passed since.
    last_elapsed: f64,
}

impl ActiveClip {
    /// A clip that doesn't loop is done once playback has passed its end.
    fn is_finished(&self, t: f64) -> bool {
        !self.clip.loops && t - self.start > self.clip.duration
    }
}

/// Additive keyframed clips: the mode's entry clip, activities, gestures and kneading. Clip paw
/// targets become `frame.paw_pulls`.
#[derive(Clone)]
pub struct ClipLayer {
    specs: BTreeMap<ClipID, ClipSpec>,
    clips: Vec<ActiveClip>,
    kneading: Kneading,
    rng: Random,
}

impl ClipLayer {
    pub fn new(clips: BTreeMap<ClipID, ClipSpec>) -> ClipLayer {
        ClipLayer {
            specs: clips,
            clips: vec![],
            kneading: Kneading::standard(),
            rng: Random::new(0xC11B5),
        }
    }

    /// Starts (or restarts) a clip from the catalog. A clip the catalog doesn't know is ignored.
    fn start(&mut self, id: ClipID, from_activity: bool, ctx: &mut AnimationContext) {
        self.cut(ctx, |c| c.clip.id() == id);
        let Some(spec) = self.specs.get(&id) else {
            return;
        };
        let mirror = if spec.mirrors_randomly {
            self.rng.bool()
        } else {
            false
        };
        self.clips.push(ActiveClip {
            clip: spec.clip_for(&ctx.layout),
            start: ctx.now,
            mirror,
            from_activity,
            last_elapsed: 0.0,
        });
        ctx.clip_events.push(ClipEvent::Started(id));
    }

    /// Removes the clips matching `is_cut` before they finish, reporting each as cut.
    fn cut(&mut self, ctx: &mut AnimationContext, is_cut: impl Fn(&ActiveClip) -> bool) {
        for c in self.clips.iter().filter(|c| is_cut(c)) {
            ctx.clip_events.push(ClipEvent::Ended {
                clip: c.clip.id(),
                cut: true,
            });
        }
        self.clips.retain(|c| !is_cut(c));
    }
}

fn apply_sample(
    s: &ClipSample,
    mirror: bool,
    p: &mut Pose,
    overrides: &mut PawPair<Option<(Point, f64)>>,
) {
    let m = if mirror { -1.0 } else { 1.0 };
    for (&ch, &v) in &s.values {
        match ch {
            PoseChannel::BodyLean => p.body_lean += v * m,
            PoseChannel::BodyLift => p.body_lift += v,
            PoseChannel::BodySquash => p.body_squash += v,
            PoseChannel::HeadX => p.head_offset.dx += v * m,
            PoseChannel::HeadY => p.head_offset.dy += v,
            PoseChannel::HeadTilt => p.head_tilt += v * m,
            PoseChannel::EarL => {
                if mirror {
                    p.ear_r += v
                } else {
                    p.ear_l += v
                }
            }
            PoseChannel::EarR => {
                if mirror {
                    p.ear_l += v
                } else {
                    p.ear_r += v
                }
            }
            PoseChannel::EyeOpen => p.eye_open += v,
            PoseChannel::Pupil => p.pupil += v,
            PoseChannel::GazeX => p.gaze.dx += v * m,
            PoseChannel::GazeY => p.gaze.dy += v,
            PoseChannel::MouthOpen => p.mouth_open += v,
            PoseChannel::Tongue => p.tongue += v,
            PoseChannel::Whiskers => p.whiskers += v,
            PoseChannel::ShoulderLift => p.shoulder_lift += v,
            PoseChannel::TailBase => p.tail_base += v,
            PoseChannel::TailCurl => p.tail_curl += v,
            PoseChannel::EyeSmile => p.eye_smile += v,
            PoseChannel::PawScale => p.paw_scale += v,
            PoseChannel::Duck => p.duck += v,
            PoseChannel::PawLWeight | PoseChannel::PawRWeight => {}
        }
    }
    let mirrored = |pt: Point| {
        if mirror {
            Point::new(200.0 - pt.x, pt.y)
        } else {
            pt
        }
    };
    if let (Some(pt), Some(&w)) = (s.paw_l, s.values.get(&PoseChannel::PawLWeight))
        && w > 0.0
    {
        overrides[if mirror { Paw::Right } else { Paw::Left }] = Some((mirrored(pt), w));
    }
    if let (Some(pt), Some(&w)) = (s.paw_r, s.values.get(&PoseChannel::PawRWeight))
        && w > 0.0
    {
        overrides[if mirror { Paw::Left } else { Paw::Right }] = Some((mirrored(pt), w));
    }
}

impl AnimationLayer for ClipLayer {
    fn enter(&mut self, mode: &ResolvedMode, previous: &ResolvedMode, ctx: &mut AnimationContext) {
        let lifecycle = mode.get::<AnimationLifecycle>();
        self.kneading = mode.get::<Kneading>();
        if lifecycle.clears_activity_clips_on_enter {
            self.cut(ctx, |c| c.from_activity || c.clip.id() == ClipID::KNEAD);
        }
        for id in previous.get::<AnimationLifecycle>().clips_cleared_on_exit {
            self.cut(ctx, |c| c.clip.id() == id);
        }
        if let Some(clip) = lifecycle.clip_on_enter {
            self.start(clip, false, ctx);
        }
    }

    fn receive(&mut self, output: &BrainOutput, ctx: &mut AnimationContext) {
        if let Some(a) = &output.started_activity {
            self.start(a.clip, true, ctx);
        }
        for g in &output.gestures {
            self.start(g.clip, false, ctx);
        }
        if let Some(after) = self.kneading.after
            && ctx.now - ctx.mode_since > after
            && !self.clips.iter().any(|c| c.clip.id() == ClipID::KNEAD)
        {
            self.start(ClipID::KNEAD, false, ctx);
        }
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let t = ctx.now;
        for c in self.clips.iter_mut().filter(|c| !c.clip.loops) {
            let from = c.last_elapsed;
            let to = min(t - c.start, c.clip.duration);
            for m in c.clip.markers.iter().filter(|m| m.at > from && m.at <= to) {
                ctx.clip_events
                    .push(ClipEvent::Marker(c.clip.id(), m.name.clone()));
            }
            c.last_elapsed = to;
        }
        for c in self.clips.iter().filter(|c| c.is_finished(t)) {
            ctx.clip_events.push(ClipEvent::Ended {
                clip: c.clip.id(),
                cut: false,
            });
        }
        self.clips.retain(|c| !c.is_finished(t));
        for c in &self.clips {
            let s = c.clip.sample(t - c.start);
            apply_sample(&s, c.mirror, &mut frame.pose, &mut frame.paw_pulls);
        }
    }
}
