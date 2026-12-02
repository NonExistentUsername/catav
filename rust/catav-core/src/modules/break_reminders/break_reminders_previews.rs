//! `Modules/BreakReminders/BreakRemindersPreviews.swift`.

use super::break_reminders_module::BreakRemindersModule;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::modes::mode::Mode;

/// `BreakRemindersModule`'s previews. A four-second "Every", so the nudge comes after a few words.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    vec![
        BehaviorPreview::new(
            "nudge",
            "The nudge",
            "After the “Every” time of typing without a break.",
            10.0,
            vec![PreviewTarget::mode(Mode::BREAK_NUDGE)],
        )
        .with_setup(|c| c.modules.set(BreakRemindersModule::EVERY, 4.0))
        .with_steps(PreviewStep::type_text(&"keep going ".repeat(2), 0.5, 0.3)),
    ]
}
