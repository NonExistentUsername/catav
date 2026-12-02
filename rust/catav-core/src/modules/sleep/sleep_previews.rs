//! `Modules/Sleep/SleepPreviews.swift`.

use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::cat_brain::BrainConfig;
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::mode::Mode;
use crate::keyboard::key_code::KeyCode;

/// `SleepModule`'s previews. A short "Fall asleep after" (30 s), so the wait is a few seconds of
/// skip.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let quick = |c: &mut BrainConfig| c.set_sleep_delay(30.0);
    vec![
        BehaviorPreview::new(
            "fallAsleep",
            "Falls asleep",
            "When you’ve been away for the “Fall asleep after” time.",
            25.0,
            vec![
                PreviewTarget::mode(Mode::DROWSY),
                PreviewTarget::mode(Mode::ASLEEP),
            ],
        )
        .with_setup(quick)
        .with_skip(12.0),
        BehaviorPreview::new(
            "wake",
            "Wakes with a start",
            "When you type while it’s asleep.",
            6.0,
            vec![
                PreviewTarget::mode(Mode::ASLEEP),
                PreviewTarget::gesture(Gesture::startle()),
            ],
        )
        .with_setup(quick)
        .with_skip(31.0)
        .with_steps(PreviewStep::key(KeyCode::J, "j", 34.0)),
    ]
}
