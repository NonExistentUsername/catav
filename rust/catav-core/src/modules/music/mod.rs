//! `Modules/Music/`. `AudioActivitySensor` (the Mac's audio processes) stays in the Mac shell
//! (phase 3); the classification it uses, `AudioActivity::classify`, is here.

pub mod listening_modes;
pub mod music_fact;
pub mod music_module;
mod music_previews;
