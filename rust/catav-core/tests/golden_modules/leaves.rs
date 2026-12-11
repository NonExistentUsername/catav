//! The leaves the golden traces never enter.

use super::scenario::{ModuleScenario, Subject, sense};
use catav_core::behavior::modes::mode::Mode;
use catav_core::modules::battery::battery_fact::BatteryChanged;

pub fn battery_flat() -> ModuleScenario {
    ModuleScenario::new(10.0, 10.0)
        .with_events(vec![(
            1.0,
            sense(BatteryChanged {
                level: Some(0.07),
                charging: false,
            }),
        )])
        .showing(vec![
            Subject::Mode(Mode::BATTERY_FLAT),
            Subject::Why("BatteryNearlyEmpty"),
        ])
}
