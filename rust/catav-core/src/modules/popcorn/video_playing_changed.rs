//! `Modules/Popcorn/VideoPlayingChanged.swift`: the stimulus (`VideoSense` comes with Music).

use crate::behavior::senses::stimulus::Stimulus;

/// A video started or stopped playing on the person's screen. Only yes or no: never which app or
/// what is on screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct VideoPlayingChanged {
    pub on: bool,
}

impl Stimulus for VideoPlayingChanged {}
