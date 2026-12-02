//! `Modules/IdleLife/TailCurlActivity.swift`.

use crate::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel::*};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static TAIL_CURL: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "tailCurl",
        2.0,
        2.0,
        ClipSpec::new("tailCurl", false, |_| {
            Clip::new(
                2.4,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.7, &[(TailBase, -0.45), (TailCurl, -0.9)]),
                    ClipKey::new(1.4, &[(TailBase, -0.45), (TailCurl, -0.9)]),
                    ClipKey::new(1.9, &[(TailBase, 0.08), (TailCurl, 0.25)]),
                    ClipKey::new(2.4, &[]),
                ],
            )
        }),
    )
});

impl Activity {
    /// The tail curls in, then flicks back out.
    pub fn tail_curl() -> Activity {
        TAIL_CURL.clone()
    }
}
