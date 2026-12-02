//! `CatKitTests/ClipEventTests.swift`.

mod support;

use catav_core::animation::animation_layer::{
    AnimationContext, AnimationLayer, ClipEvent, LayerSpec,
};
use catav_core::animation::clips::{Clip, ClipKey, ClipMarker, ClipSpec};
use catav_core::behavior::activity::Activity;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::keyboard::key_code::KeyCode;
use std::sync::{Arc, Mutex};
use support::test_cat::TestCat;

/// Collects the clip events a layer hears, with the time of each.
#[derive(Clone, Default)]
struct EventLog {
    items: Arc<Mutex<Vec<(f64, ClipEvent)>>>,
}

impl EventLog {
    fn add(&self, t: f64, e: ClipEvent) {
        self.items.lock().unwrap().push((t, e));
    }

    fn events(&self) -> Vec<ClipEvent> {
        self.items
            .lock()
            .unwrap()
            .iter()
            .map(|(_, e)| e.clone())
            .collect()
    }

    fn timed(&self) -> Vec<(f64, ClipEvent)> {
        self.items.lock().unwrap().clone()
    }
}

struct RecorderLayer {
    log: EventLog,
}

impl AnimationLayer for RecorderLayer {
    fn clip_event(&mut self, event: &ClipEvent, ctx: &mut AnimationContext) {
        self.log.add(ctx.now, event.clone());
    }
}

fn probe_activity() -> Activity {
    Activity::new(
        "probe",
        0.0,
        0.0,
        ClipSpec::new("probe", false, |_| {
            Clip::new(1.0, vec![ClipKey::new(0.0, &[]), ClipKey::new(1.0, &[])])
                .with_markers(vec![ClipMarker::new("mid", 0.5)])
        }),
    )
    .with_wakes(false)
}

fn make_cat(log: &EventLog, fps: f64) -> TestCat {
    let log = log.clone();
    let catalog = BehaviorCatalog::standard()
        .adding_activity(probe_activity())
        .adding_layer_after(
            LayerSpec::new("recorder", move |_, _| {
                Box::new(RecorderLayer { log: log.clone() })
            }),
            "clips",
        );
    TestCat::with(Arc::new(catalog), BrainConfig::new(), fps, false)
}

#[test]
fn markers_fire_once_even_when_a_frame_jumps_past_them() {
    let log = EventLog::default();
    let mut cat = make_cat(&log, 1.1); // frames at 0, 0.91, 1.82: one frame jumps over the marker and the end
    let probe = probe_activity();
    cat.play(&probe, 0.0);
    cat.run(2.0);
    assert_eq!(
        log.events(),
        [
            ClipEvent::Started(probe.clip),
            ClipEvent::Marker(probe.clip, "mid".to_string()),
            ClipEvent::Ended {
                clip: probe.clip,
                cut: false
            },
        ]
    );
}

#[test]
fn a_clip_cut_short_reports_ended_cut() {
    let log = EventLog::default();
    let mut cat = make_cat(&log, 30.0);
    let probe = probe_activity();
    cat.play(&probe, 0.0);
    cat.press(KeyCode(0), 0.3);
    cat.run(1.5);
    assert_eq!(
        log.events(),
        [
            ClipEvent::Started(probe.clip),
            ClipEvent::Ended {
                clip: probe.clip,
                cut: true
            },
        ]
    );
}

#[test]
fn restarting_a_clip_ends_the_old_one_cut() {
    let log = EventLog::default();
    let mut cat = make_cat(&log, 30.0);
    let probe = probe_activity();
    cat.play(&probe, 0.0);
    cat.play(&probe, 0.3);
    cat.run(2.0);
    assert_eq!(
        log.events(),
        [
            ClipEvent::Started(probe.clip),
            ClipEvent::Ended {
                clip: probe.clip,
                cut: true
            },
            ClipEvent::Started(probe.clip),
            ClipEvent::Marker(probe.clip, "mid".to_string()),
            ClipEvent::Ended {
                clip: probe.clip,
                cut: false
            },
        ]
    );
    let marker = log
        .timed()
        .into_iter()
        .find(|(_, e)| *e == ClipEvent::Marker(probe.clip, "mid".to_string()))
        .unwrap();
    assert!((marker.0 - 0.8).abs() < 0.05);
}
