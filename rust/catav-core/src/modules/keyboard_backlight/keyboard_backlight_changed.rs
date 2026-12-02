//! `Modules/Backlight/KeyboardBacklightChanged.swift`.

use super::keyboard_backlight_module::KeyboardBacklightModule;
use crate::behavior::modes::brain_facts::{BrainFacts, Fact};
use crate::behavior::senses::projection::Projection;
use crate::behavior::senses::stimulus::Stimulus;

/// The Mac's keyboard backlight level (0 … 1; 0 while it's dimmed for inactivity or switched off),
/// or `None` when this Mac doesn't report one. Sent by the app on change, only while it's wanted.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct KeyboardBacklightChanged {
    pub level: Option<f64>,
}

impl Stimulus for KeyboardBacklightChanged {}

/// The last level the Mac reported (`None`: none, or no backlit keyboard).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct KeyboardBacklight {
    pub reported: Option<f64>,
}

impl Fact for KeyboardBacklight {
    fn initial() -> KeyboardBacklight {
        KeyboardBacklight::default()
    }
}

/// Keeps `KeyboardBacklight` from `KeyboardBacklightChanged`, and forgets the level while Sync
/// isn't wanted, so coming back to Sync never flashes an old level before the first fresh reading.
#[derive(Clone, Copy, Debug, Default)]
pub struct KeyboardBacklightProjection;

impl Projection for KeyboardBacklightProjection {
    fn clone_box(&self) -> Box<dyn Projection> {
        Box::new(*self)
    }

    fn tick(&mut self, facts: &mut BrainFacts, _t: f64) {
        if facts.fact::<KeyboardBacklight>().reported.is_some()
            && !KeyboardBacklightModule::wants_readings(&facts.config.modules)
        {
            let mut b = facts.fact::<KeyboardBacklight>();
            b.reported = None;
            facts.set_fact(b);
        }
    }

    fn receive(&mut self, stimulus: &dyn Stimulus, facts: &mut BrainFacts, _t: f64) {
        let Some(s) = stimulus.get::<KeyboardBacklightChanged>() else {
            return;
        };
        let mut b = facts.fact::<KeyboardBacklight>();
        b.reported = s.level;
        facts.set_fact(b);
    }
}
