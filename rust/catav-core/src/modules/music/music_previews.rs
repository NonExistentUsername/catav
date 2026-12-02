//! `Modules/Music/MusicPreviews.swift`.

use super::music_fact::{AudioActivity, AudioActivityChanged};
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::modes::mode::Mode;
use crate::behavior::module::ModuleID;
use crate::modules::headphones::headphones_changed::HeadphonesChanged;

/// `MusicModule`'s previews.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let music = AudioActivityChanged {
        activity: AudioActivity {
            music_app: true,
            browser: false,
            microphone: false,
        },
    };
    vec![
        BehaviorPreview::new(
            "music",
            "Music",
            "While music plays, and you’re not typing.",
            10.0,
            vec![PreviewTarget::mode(Mode::LISTENING)],
        )
        .with_steps(vec![PreviewStep::send(music, 0.3)]),
        BehaviorPreview::new(
            "headphones",
            "With headphones",
            "While music plays in your headphones.",
            10.0,
            vec![PreviewTarget::mode(Mode::LISTENING_WITH_HEADPHONES)],
        )
        // so the cat wears its own pair too
        .with_setup(|c| c.modules.set_on(ModuleID::HEADPHONES, true))
        .with_steps(vec![
            PreviewStep::send(HeadphonesChanged { on: true }, 0.2),
            PreviewStep::send(music, 0.3),
        ]),
    ]
}
