//! `Modules/Popcorn/VideoPlayingChanged.swift`.

use super::popcorn_module::PopcornModule;
use crate::behavior::module_settings::ModuleSettings;
use crate::behavior::senses::stimulus::Stimulus;
use crate::modules::music::music_module::MusicModule;

/// A video started or stopped playing on the person's screen. Only yes or no: never which app or
/// what is on screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VideoPlayingChanged {
    pub on: bool,
}

impl Stimulus for VideoPlayingChanged {}

/// When the app watches for video: for Popcorn, and for Music (a browser playing a video isn't
/// music).
pub struct VideoSense;

impl VideoSense {
    pub fn wanted(settings: &ModuleSettings) -> bool {
        settings.is_on(&PopcornModule) || settings.is_on(&MusicModule)
    }
}
