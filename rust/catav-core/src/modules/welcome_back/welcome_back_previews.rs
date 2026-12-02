//! `Modules/WelcomeBack/WelcomeBackPreviews.swift`.

use super::welcome_back_module::WelcomeBackModule;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::gesture::Gesture;
use crate::keyboard::key_code::KeyCode;

/// `WelcomeBackModule`'s previews. The absence shortened to a minute in the sandbox, so it fits
/// the preview's skip.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    vec![
        BehaviorPreview::new(
            "back",
            "Back after hours",
            "When you come back after the time you chose.",
            6.0,
            vec![PreviewTarget::gesture(Gesture::welcome_back())],
        )
        .with_setup(|c| c.modules.set(WelcomeBackModule::AFTER, 60.0))
        .with_skip(62.0)
        .with_steps(PreviewStep::key(KeyCode::J, "j", 64.0)),
    ]
}
