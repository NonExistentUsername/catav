//! `Modules/Battery/BatteryPreviews.swift`.

use super::battery_fact::BatteryChanged;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::mode::Mode;
use crate::behavior::props::PropID;

/// `BatteryModule`'s previews.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let battery = |level: f64, charging: bool| BatteryChanged {
        level: Some(level),
        charging,
    };
    vec![
        BehaviorPreview::new(
            "low",
            "Low battery",
            "Below 20 %.",
            5.0,
            vec![PreviewTarget::mode(Mode::BATTERY_LOW)],
        )
        .with_steps(vec![PreviewStep::send(battery(0.15, false), 0.3)]),
        BehaviorPreview::new(
            "flat",
            "Nearly empty",
            "Below 10 %, while you’re away.",
            5.0,
            vec![PreviewTarget::mode(Mode::BATTERY_FLAT)],
        )
        .with_steps(vec![PreviewStep::send(battery(0.07, false), 0.3)]),
        BehaviorPreview::new(
            "pluggedIn",
            "Plugged in",
            "When you plug in the charger.",
            5.0,
            vec![
                PreviewTarget::gesture(Gesture::perk_up()),
                PreviewTarget::prop(PropID::CHARGING_BOLT, None),
            ],
        )
        .with_steps(vec![
            PreviewStep::send(battery(0.15, false), 0.3),
            PreviewStep::send(battery(0.15, true), 2.0),
        ]),
    ]
}
