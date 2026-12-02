//! `Modules/Christmas/SnowShakeLayer.swift`.

use crate::animation::animation_layer::{
    AnimationContext, AnimationFrame, AnimationLayer, ClipEvent,
};
use crate::animation::clips::ClipID;
use crate::behavior::modes::mode::Mode;
use crate::behavior::modes::mode_tree::ResolvedMode;
use crate::behavior::props::PropID;
use crate::math::{max, min};
use std::collections::BTreeSet;
use std::f64::consts::PI;

/// When the snow on the ears resets (its fill drops) and the cat is resting with no other clip
/// playing, it shakes its head and flicks its ears for a moment while the caps shrink away. In any
/// other mood, or over another clip, the snow just slides off: no motion. A shake stops at once if
/// the cat leaves resting (the person starts typing).
#[derive(Clone, Debug, Default)]
pub(crate) struct SnowShakeLayer {
    resting: bool,
    playing: BTreeSet<ClipID>,
    last_fill: Option<f64>,
    /// When the running shake began, and how full the caps were.
    shake: Option<(f64, f64)>,
}

impl SnowShakeLayer {
    const DURATION: f64 = 0.6;
}

impl AnimationLayer for SnowShakeLayer {
    fn enter(
        &mut self,
        mode: &ResolvedMode,
        _previous: &ResolvedMode,
        _ctx: &mut AnimationContext,
    ) {
        self.resting = mode.path.contains(&Mode::RESTING);
        if !self.resting {
            self.shake = None;
        }
    }

    fn clip_event(&mut self, event: &ClipEvent, _ctx: &mut AnimationContext) {
        match event {
            ClipEvent::Started(id) => {
                self.playing.insert(*id);
            }
            ClipEvent::Ended { clip, .. } => {
                self.playing.remove(clip);
            }
            ClipEvent::Marker(..) => {}
        }
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let Some(i) = frame
            .pose
            .props
            .iter()
            .position(|p| p.id == PropID::SETTLED_SNOW)
        else {
            self.last_fill = None;
            self.shake = None;
            return;
        };
        let fill = frame.pose.props[i].fill;
        if let Some(last) = self.last_fill
            && last - fill > 0.5
            && self.resting
            && self.playing.is_empty()
        {
            self.shake = Some((ctx.now, last));
        }
        self.last_fill = Some(fill);
        let Some((start, shake_fill)) = self.shake else {
            return;
        };
        let u = (ctx.now - start) / Self::DURATION;
        if !(0.0..1.0).contains(&u) {
            self.shake = None;
            return;
        }
        // The caps shrink away as the head shakes them off (gone by 80 % of the shake).
        let g = min(1.0, u / 0.8);
        let gone = g * g * (3.0 - 2.0 * g);
        frame.pose.props[i].fill = max(fill, shake_fill * (1.0 - gone));
        // Two and a half swings: a whole number would vanish when sampled at 10 fps (sleepy rates).
        let wave = (u * 5.0 * PI).sin() * (1.0 - u) * ctx.motion();
        frame.pose.head_tilt += 0.14 * wave;
        frame.pose.ear_l += 0.3 * wave;
        frame.pose.ear_r -= 0.3 * wave;
    }
}
