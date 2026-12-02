//! `Modules/Popcorn/PopcornPreviews.swift`.

use super::popcorn_module::PopcornModule;
use super::video_playing_changed::VideoPlayingChanged;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::modes::mode::Mode;
use crate::behavior::props::PropID;

/// `PopcornModule`'s previews. A video starts; the snack is forced so each scene shows its own (tea
/// needs no winter date).
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let video = || vec![PreviewStep::send(VideoPlayingChanged { on: true }, 0.5)];
    vec![
        BehaviorPreview::new(
            "popcorn",
            "Popcorn",
            "While a video plays.",
            12.0,
            vec![
                PreviewTarget::mode(Mode::WATCHING_VIDEO),
                PreviewTarget::prop(PropID::POPCORN_BUCKET, None),
            ],
        )
        .with_setup(|c| c.modules.set(PopcornModule::SNACK, 1.0))
        .with_steps(video()),
        BehaviorPreview::new(
            "tea",
            "Winter tea",
            "While a video plays, in winter.",
            12.0,
            vec![
                PreviewTarget::mode(Mode::WATCHING_VIDEO),
                PreviewTarget::prop(PropID::TEA_MUG, None),
            ],
        )
        .with_setup(|c| c.modules.set(PopcornModule::SNACK, 2.0))
        .with_steps(video()),
    ]
}
