//! `Modules/Dozing/DozingPreviews.swift`.

use super::dozing_module::DozingModule;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::cat_brain::BrainConfig;
use crate::behavior::gesture::Gesture;
use crate::behavior::modes::mode::Mode;

/// `DozingModule`'s previews. A one-minute "after", so the long stretch of typing is a skip.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let pangram = "the quick brown fox jumps over the lazy dog ";
    let quick = |c: &mut BrainConfig| c.modules.set(DozingModule::AFTER, 60.0);
    vec![
        BehaviorPreview::new(
            "nodOff",
            "Nods off at the keys",
            "After a long stretch of typing.",
            14.0,
            vec![PreviewTarget::mode(Mode::DOZING_AT_KEYS)],
        )
        .with_setup(quick)
        .with_skip(56.0)
        .with_steps(PreviewStep::type_text(&pangram.repeat(9), 1.0, 0.25)),
        BehaviorPreview::new(
            "caught",
            "Caught napping",
            "When you stop typing while it dozes.",
            14.0,
            vec![
                PreviewTarget::mode(Mode::DOZING_AT_KEYS),
                PreviewTarget::gesture(Gesture::caught_napping()),
            ],
        )
        .with_setup(quick)
        .with_skip(56.0)
        // Typing stops at 64 s, a few seconds into the doze.
        .with_steps(PreviewStep::type_text(&pangram.repeat(6)[..252], 1.0, 0.25)),
    ]
}
