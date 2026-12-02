//! `CatKit/Modules/NightEyes/NightLight.swift`'s `NightLightDrawing` (the prop is
//! `catav_core::modules::night_eyes::night_light`).

use crate::props::presence;
use crate::render::prop_layers::{PropArt, PropOutput};
use crate::scene::{PropScene, SceneLight};
use crate::theme::CatTheme;
use catav_core::animation::layers::props_layer::PropPose;
use catav_core::behavior::props::PropState;
use catav_core::modules::night_eyes::night_eyes_module::NightEyesModule;

/// No layers: it dims the scene by the night's amount (`NightEyesModule::DIM` at full night),
/// fading with the prop's pop-in and leave.
#[derive(Clone, Copy, Debug, Default)]
pub struct NightLightDrawing;

impl NightLightDrawing {
    pub fn new() -> NightLightDrawing {
        NightLightDrawing
    }
}

impl PropArt for NightLightDrawing {
    fn draw(
        &mut self,
        _state: &PropState,
        pose: &PropPose,
        _scene: &PropScene,
        _theme: &CatTheme,
        _clock: f64,
    ) -> PropOutput {
        let fade = presence(pose);
        PropOutput {
            light: Some(SceneLight::new(NightEyesModule::DIM * pose.fill * fade)),
            ..PropOutput::default()
        }
    }
}
