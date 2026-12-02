//! `Modules/Christmas/ChristmasPreviews.swift`.

use super::christmas_module::ChristmasModule;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::props::PropID;
use crate::behavior::senses::local_time::LocalTime;

/// `ChristmasModule`'s previews.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    vec![
        BehaviorPreview::new(
            "hatAndSnow",
            "Hat and snow",
            "Around Christmas, or as you set in “When”.",
            8.0,
            vec![
                PreviewTarget::prop(PropID::SANTA_HAT, None),
                PreviewTarget::prop(PropID::FALLING_SNOW, None),
            ],
        )
        // the scene's subject, even if switched off
        .with_setup(|c| {
            c.modules.set(ChristmasModule::HAT, true);
            c.modules.set(ChristmasModule::SNOW, true);
        })
        .with_steps(vec![PreviewStep::send(
            LocalTime::new(12, 24, 43200.0, false),
            0.1,
        )]),
        // The caps fill over ten quiet minutes (skipped); the shake comes just after.
        BehaviorPreview::new(
            "shake",
            "Snow shake",
            "Snow settles on its ears while it sits still; then it shakes it off.",
            15.0,
            vec![
                PreviewTarget::prop(PropID::SETTLED_SNOW, Some(0.9..=1.0)),
                PreviewTarget::prop(PropID::SETTLED_SNOW, Some(0.0..=0.1)),
            ],
        )
        .with_setup(|c| {
            c.modules.set(ChristmasModule::WHEN, 2.0);
            c.modules.set(ChristmasModule::SNOW, true);
        })
        .with_skip(590.0),
    ]
}
