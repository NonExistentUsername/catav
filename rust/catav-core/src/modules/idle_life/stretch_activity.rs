//! `Modules/IdleLife/StretchActivity.swift`.

use crate::animation::clips::{Clip, ClipSpec};
use crate::behavior::activity::Activity;
use std::sync::LazyLock;

static STRETCH: LazyLock<Activity> = LazyLock::new(|| {
    Activity::new(
        "stretch",
        1.0,
        1.0,
        ClipSpec::new("stretch", false, |a| Clip::stretch_clip(2.8, false, a)),
    )
});

impl Activity {
    /// A full front stretch, paws reaching toward the viewer.
    pub fn stretch() -> Activity {
        STRETCH.clone()
    }
}
