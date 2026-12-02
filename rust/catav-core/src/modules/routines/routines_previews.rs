//! `Modules/Routines/RoutinesPreviews.swift`.

use super::routines_module::RoutinesModule;
use crate::behavior::activity::Activity;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::props::PropID;

/// `RoutinesModule`'s previews.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let when = "Now and then while you’re away, between naps.";
    vec![
        BehaviorPreview::new(
            "eat",
            "Eats",
            when,
            31.0,
            vec![
                PreviewTarget::activity(Activity::eat_meal()),
                PreviewTarget::prop(PropID::FOOD_BOWL, None),
            ],
        )
        .with_steps(vec![PreviewStep::play(Activity::eat_meal(), 0.5)]),
        BehaviorPreview::new(
            "wash",
            "Washes",
            when,
            25.0,
            vec![PreviewTarget::activity(Activity::wash())],
        )
        .with_steps(vec![PreviewStep::play(Activity::wash(), 0.5)]),
        BehaviorPreview::new(
            "paperClip",
            "Paper clip",
            when,
            15.0,
            vec![
                PreviewTarget::activity(Activity::bat_paper_clip()),
                PreviewTarget::prop(PropID::PAPER_CLIP, None),
            ],
        )
        .with_setup(|c| c.modules.set(RoutinesModule::PAPER_CLIP, true))
        .with_steps(vec![PreviewStep::play(Activity::bat_paper_clip(), 0.5)]),
        BehaviorPreview::new(
            "litter",
            "Litter box",
            when,
            17.0,
            vec![
                PreviewTarget::activity(Activity::litter_trip()),
                PreviewTarget::prop(PropID::LITTER_PUFFS, None),
            ],
        )
        .with_steps(vec![PreviewStep::play(Activity::litter_trip(), 0.5)]),
    ]
}
