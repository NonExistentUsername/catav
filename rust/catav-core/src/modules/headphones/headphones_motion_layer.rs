//! `Modules/Headphones/HeadphonesMotionLayer.swift`.

use crate::animation::animation_layer::{
    AnimationContext, AnimationFrame, AnimationLayer, ClipEvent,
};
use crate::animation::layers::props_layer::PropsLayer;
use crate::behavior::gesture::Gesture;
use crate::behavior::props::PropID;

/// While the put-on gesture plays, the headphones wait for its "on" marker, then pop in; without
/// the gesture (typing, asleep, budget) `PropsLayer`'s own pop-in stands.
#[derive(Clone, Debug, Default)]
pub(crate) struct HeadphonesMotionLayer {
    waiting_for_marker: bool,
    pop_in_from: Option<f64>,
}

impl AnimationLayer for HeadphonesMotionLayer {
    fn clip_event(&mut self, event: &ClipEvent, ctx: &mut AnimationContext) {
        let put_on = Gesture::put_on_headphones().clip;
        match event {
            ClipEvent::Started(id) if *id == put_on => {
                self.waiting_for_marker = true;
                self.pop_in_from = None;
            }
            ClipEvent::Marker(id, name) if *id == put_on && name == "on" => {
                self.waiting_for_marker = false;
                self.pop_in_from = Some(ctx.now);
            }
            ClipEvent::Ended { clip, .. } if *clip == put_on && self.waiting_for_marker => {
                self.waiting_for_marker = false;
                self.pop_in_from = Some(ctx.now);
            }
            _ => {}
        }
    }

    fn apply(&mut self, frame: &mut AnimationFrame, ctx: &mut AnimationContext) {
        let Some(i) = frame
            .pose
            .props
            .iter()
            .position(|p| p.id == PropID::HEADPHONES)
        else {
            return;
        };
        if self.waiting_for_marker {
            frame.pose.props[i].shown = 0.0;
            return;
        }
        let Some(from) = self.pop_in_from else {
            return;
        };
        let u = (ctx.now - from) / PropsLayer::POP_IN;
        if u >= 1.0 {
            self.pop_in_from = None;
            return;
        }
        frame.pose.props[i].shown = if ctx.reduce_motion {
            PropsLayer::ease_out(u)
        } else {
            PropsLayer::overshoot(u)
        };
    }
}
