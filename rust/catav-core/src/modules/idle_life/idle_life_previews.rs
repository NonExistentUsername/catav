//! `Modules/IdleLife/IdleLifePreviews.swift`.

use crate::behavior::activity::Activity;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};

/// `IdleLifeModule`'s previews: each activity, played half a second in.
pub(super) fn previews() -> Vec<BehaviorPreview> {
    let when = "Now and then when you’re not typing.";
    let scenes: [(&'static str, &'static str, Activity); 8] = [
        ("stretch", "Stretch", Activity::stretch()),
        ("yawn", "Yawn", Activity::yawn()),
        ("groom", "Groom", Activity::groom()),
        ("slowBlink", "Slow blink", Activity::slow_blink()),
        ("lookAround", "Look around", Activity::look_around()),
        ("earTwitch", "Ear twitch", Activity::ear_twitch()),
        ("tailCurl", "Tail curl", Activity::tail_curl()),
        ("sitShift", "Shifts position", Activity::sit_shift()),
    ];
    scenes
        .into_iter()
        .map(|(id, title, a)| {
            let length = a.duration + 1.0;
            BehaviorPreview::new(
                id,
                title,
                when,
                length,
                vec![PreviewTarget::activity(a.clone())],
            )
            .with_steps(vec![PreviewStep::play(a, 0.5)])
        })
        .collect()
}
