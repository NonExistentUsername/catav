//! `Modules/Headphones/HeadphonesPreviews.swift`.

use super::headphones_changed::HeadphonesChanged;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::gesture::Gesture;
use crate::behavior::props::PropID;

/// `HeadphonesModule`'s previews.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    vec![
        BehaviorPreview::new(
            "putOn",
            "Puts them on",
            "When you wear headphones.",
            8.0,
            vec![
                PreviewTarget::gesture(Gesture::put_on_headphones()),
                PreviewTarget::prop(PropID::HEADPHONES, None),
            ],
        )
        .with_steps(vec![
            PreviewStep::send(HeadphonesChanged { on: true }, 0.8),
            PreviewStep::send(HeadphonesChanged { on: false }, 6.0),
        ]),
    ]
}
