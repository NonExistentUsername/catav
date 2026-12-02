//! `Modules/NightEyes/NightEyesPreviews.swift`.

use super::night_eyes_module::NightEyesModule;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::cat_brain::BrainConfig;
use crate::behavior::props::PropID;
use crate::behavior::senses::local_time::LocalTime;
use crate::behavior::senses::sun::{Sun, SunDay};

/// `NightEyesModule`'s previews: midsummer in Amsterdam, at sunset (half dark) and at midnight.
/// The person's location, if set, is left out here so the scenes always show night.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let at = |seconds: f64| {
        vec![PreviewStep::send(
            LocalTime {
                month: 6,
                day: 21,
                seconds_into_day: seconds,
                southern: false,
                utc_offset: 7200.0,
                zone_latitude: Some(52.37),
                zone_longitude: Some(4.90),
                daylight_saving: true,
            },
            0.1,
        )]
    };
    let sunset = match Sun::day(6, 21, 7200.0, 52.37, 4.90) {
        SunDay::Normal { sunset, .. } => sunset,
        _ => 22.0 * 3600.0,
    };
    let here = |c: &mut BrainConfig| {
        c.modules.set(NightEyesModule::WHEN, 0.0);
        c.modules.set(NightEyesModule::LOCATED, false);
    };
    vec![
        BehaviorPreview::new(
            "nightfall",
            "Nightfall",
            "Around sunset, where you are.",
            8.0,
            vec![PreviewTarget::prop(PropID::NIGHT_LIGHT, Some(0.4..=0.6))],
        )
        .with_setup(here)
        .with_steps(at(sunset)),
        BehaviorPreview::new(
            "night",
            "Night",
            "After dark.",
            6.0,
            vec![PreviewTarget::prop(PropID::NIGHT_LIGHT, Some(0.99..=1.0))],
        )
        .with_setup(here)
        .with_steps(at(3600.0)),
    ]
}
