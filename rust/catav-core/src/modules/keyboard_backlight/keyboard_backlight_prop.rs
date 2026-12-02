//! `Modules/Backlight/KeyboardBacklightProp.swift`: the prop's logic (`KeyboardBacklightDrawing`,
//! which eases the keyboard's lighting to the level, is phase 2).

use super::keyboard_backlight_changed::KeyboardBacklight;
use super::keyboard_backlight_module::KeyboardBacklightModule;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::props::{Prop, PropID};

impl PropID {
    pub const KEYBOARD_BACKLIGHT: PropID = PropID::new("keyboardBacklight");
}

/// The keyboard's backlight as a prop: its fill is the level to show (Sync: the Mac's; Custom: the
/// slider's). Nothing for Off, or Sync without a lit backlight (so in daylight it costs nothing).
#[derive(Clone, Copy, Debug)]
pub struct KeyboardBacklightProp;

impl Prop for KeyboardBacklightProp {
    fn id(&self) -> PropID {
        PropID::KEYBOARD_BACKLIGHT
    }

    fn state(&self, facts: &BrainFacts, _t: f64) -> Option<f64> {
        let m = &facts.config.modules;
        let mode = m.get(KeyboardBacklightModule::MODE);
        if mode == 1.0 {
            None
        } else if mode == 2.0 {
            Some(m.get(KeyboardBacklightModule::BRIGHTNESS))
        } else {
            facts
                .fact::<KeyboardBacklight>()
                .reported
                .and_then(|r| if r > 0.001 { Some(r) } else { None })
        }
    }
}
