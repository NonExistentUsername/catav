//! `CatKit/Modules/NewYear/Countdown.swift`'s `CountdownDrawing` and `Countdown.color` (the prop
//! is `catav_core::modules::new_year::countdown`).

use crate::color::RGBA;
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{KeyboardLighting, PropScene};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::math::min;
use std::collections::BTreeMap;

/// Lights the second's digit, rising from a third lit to full over its first 0.15 s (never dark
/// legends on a dark key). No layers.
#[derive(Clone, Copy, Debug, Default)]
pub struct CountdownDrawing;

impl CountdownDrawing {
    /// 23:59:50 lights 0, then 9, 8 … 1 at 23:59:59.
    pub const DIGITS: [KeyCode; 10] = [
        KeyCode::ZERO,
        KeyCode::NINE,
        KeyCode::EIGHT,
        KeyCode::SEVEN,
        KeyCode::SIX,
        KeyCode::FIVE,
        KeyCode::FOUR,
        KeyCode::THREE,
        KeyCode::TWO,
        KeyCode::ONE,
    ];

    pub fn new() -> CountdownDrawing {
        CountdownDrawing
    }

    /// `Countdown.color`: white-gold.
    pub fn color() -> RGBA {
        RGBA::hex(0xFFE7A3, 1.0)
    }
}

impl PropArt for CountdownDrawing {
    /// The keycap the light rises from is the theme's (`retheme`), undimmed.
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        // 0 … 10 s into the countdown
        let into = pose.fill + 10.0;
        let counting = pose.leaving == 0.0 && (0.0..10.0).contains(&into);
        if !counting {
            return PropOutput::default();
        }
        let k = into as i64;
        let ramp = 0.35 + 0.65 * min(1.0, (into - k as f64) / 0.15);
        let keycap = theme.palette().kb_key;
        let lit = RGBA::mix(keycap, Self::color(), ramp);
        PropOutput {
            lighting: Some(KeyboardLighting::new(
                0.0,
                BTreeMap::from([(Self::DIGITS[k as usize], lit)]),
            )),
            ..PropOutput::default()
        }
    }
}
