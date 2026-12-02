//! `CatKitTests/DuckTests.swift`. The five `CatRenderer` tests (the head, mask, shadow, cut scale
//! and Santa hat drawn while ducking) are phase 2.

mod support;

use catav_core::animation::clips::{Clip, ClipKey, ClipSpec, PoseChannel};
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use std::sync::Arc;
use support::test_cat::TestCat;

fn hide() -> Activity {
    Activity::new(
        "hideProbe",
        0.0,
        0.0,
        ClipSpec::new("hideProbe", false, |_| {
            Clip::new(
                1.0,
                vec![
                    ClipKey::new(0.0, &[]),
                    ClipKey::new(0.5, &[(PoseChannel::Duck, 1.0)]),
                    ClipKey::new(1.0, &[]),
                ],
            )
        }),
    )
    .with_wakes(false)
}

#[test]
fn duck_is_a_clip_channel() {
    let catalog = Arc::new(BehaviorCatalog::standard().adding_activity(hide()));
    let mut cat = TestCat::with(catalog, BrainConfig::new(), 20.0, false);
    cat.play(&hide(), 1.0);
    cat.run(2.5);
    let at = |t: f64| -> f64 {
        let mut best = &cat.frames()[0];
        for f in cat.frames() {
            if (f.t - t).abs() < (best.t - t).abs() {
                best = f;
            }
        }
        best.pose.duck
    };
    assert!((at(1.5) - 1.0).abs() < 0.05);
    assert!(at(2.4) < 0.01);
}
