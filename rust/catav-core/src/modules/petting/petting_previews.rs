//! `Modules/Petting/PettingPreviews.swift`.

use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::modes::mode::Mode;

/// `PettingModule`'s previews.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    vec![
        BehaviorPreview::new(
            "stroke",
            "Being stroked",
            "Move the pointer back and forth over its head.",
            9.0,
            vec![PreviewTarget::mode(Mode::PETTING)],
        )
        .with_steps(PreviewStep::strokes(1.0, 7.0)),
    ]
}
