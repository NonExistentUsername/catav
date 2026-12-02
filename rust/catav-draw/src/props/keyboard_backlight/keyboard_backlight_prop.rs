//! `CatKit/Modules/Backlight/KeyboardBacklightProp.swift`'s `KeyboardBacklightDrawing` (the prop
//! is `catav_core::modules::keyboard_backlight::keyboard_backlight_prop`).

use crate::props::presence;
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{KeyboardLighting, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::math::max;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use std::collections::BTreeMap;

/// No layers: it lights the keyboard, easing to a new level (half-life 0.3 s, so once-a-second
/// readings of the Mac's own fades read as a fade, not steps; settling exactly once within 0.002)
/// and fading with the prop's pop-in and leave.
///
/// The level eases over the frames drawn: it advances only when the prop is drawn (map §4).
#[derive(Clone, Debug, Default)]
pub struct KeyboardBacklightDrawing {
    level: Option<f64>,
    last_clock: Option<f64>,
}

impl KeyboardBacklightDrawing {
    pub const HALF_LIFE: f64 = 0.3;

    /// No level yet: the first frame starts at its target.
    pub fn new() -> KeyboardBacklightDrawing {
        KeyboardBacklightDrawing::default()
    }
}

impl PropArt for KeyboardBacklightDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let target = KeyboardBacklightModule::shown(pose.fill);
        let dt = max(0.0, pose.clock - self.last_clock.unwrap_or(pose.clock));
        self.last_clock = Some(pose.clock);
        let current = self.level.unwrap_or(target);
        let next = current + (target - current) * (1.0 - 0.5f64.powf(dt / Self::HALF_LIFE));
        self.level = Some(if (target - next).abs() < 0.002 {
            target
        } else {
            next
        });
        let fade = presence(pose);
        PropOutput {
            lighting: Some(KeyboardLighting::new(
                self.level.unwrap_or(target) * fade,
                BTreeMap::new(),
            )),
            ..PropOutput::default()
        }
    }
}
