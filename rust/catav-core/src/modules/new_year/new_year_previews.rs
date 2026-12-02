//! `Modules/NewYear/NewYearPreviews.swift`.

use super::fireworks_schedule::FireworksSchedule;
use super::new_year_module::NewYearModule;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::cat_brain::BrainConfig;
use crate::behavior::modes::mode::Mode;
use crate::behavior::props::PropID;
use crate::behavior::senses::local_time::LocalTime;

/// `NewYearModule`'s previews. Each scene's subject is on even if the person switched it off
/// (their colors and light mode stay).
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let at = |month: i64, day: i64, seconds: f64| {
        vec![PreviewStep::send(
            LocalTime::new(month, day, seconds, false),
            0.1,
        )]
    };
    let garland = |c: &mut BrainConfig| {
        c.modules.set(NewYearModule::GARLANDS, true);
        c.modules.set(NewYearModule::SCARF, true);
    };
    let evening = |c: &mut BrainConfig| c.modules.set(NewYearModule::FIREWORKS, true);
    // The first burst after 8 pm on New Year's Eve (every evening's sky is the same).
    let burst = FireworksSchedule::night(1231)
        .iter()
        .find(|b| b.time > -14400.0)
        .map(|b| b.time)
        .unwrap_or(-3600.0);
    vec![
        BehaviorPreview::new(
            "garland",
            "Garland and scarf",
            "Around New Year, or as you set in “When”.",
            10.0,
            vec![PreviewTarget::prop(PropID::GARLAND, None)],
        )
        .with_setup(garland)
        .with_steps(at(12, 28, 43200.0)),
        BehaviorPreview::new(
            "fireworks",
            "Fireworks",
            "On the evening of December 31.",
            6.0,
            vec![PreviewTarget::prop(PropID::FIREWORKS, None)],
        )
        .with_setup(evening)
        .with_steps(at(12, 31, 86400.0 + burst - 1.4)),
        BehaviorPreview::new(
            "midnight",
            "Midnight",
            "The last seconds of the year: a countdown, then the finale.",
            25.0,
            vec![
                PreviewTarget::prop(PropID::COUNTDOWN, None),
                PreviewTarget::mode(Mode::NEW_YEARS_EVE),
                PreviewTarget::prop(PropID::SPARKLER, None),
            ],
        )
        .with_setup(evening)
        .with_steps(at(12, 31, 86400.0 - 14.0)),
    ]
}
