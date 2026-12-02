//! `CatKitTests/MusicTests.swift`.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::modes::strategies::FrameRatePreference;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::music::music_fact::{AudioActivity, AudioActivityChanged};
use catav_core::modules::popcorn::video_playing_changed::{VideoPlayingChanged, VideoSense};
use std::collections::BTreeSet;
use support::test_cat::TestCat;

/// Music: bobs along to music apps and browsers, not to videos or calls.
fn cat() -> TestCat {
    let mut c = BrainConfig::new();
    c.set_sleep_delay(900.0);
    c.modules.set_on(ModuleID::ROUTINES, false);
    TestCat::with(BehaviorCatalog::standard(), c, 10.0, false)
}

fn audio(music_app: bool, browser: bool, microphone: bool) -> AudioActivityChanged {
    AudioActivityChanged {
        activity: AudioActivity {
            music_app,
            browser,
            microphone,
        },
    }
}

fn modes(c: &TestCat, from: f64, to: f64) -> BTreeSet<Mode> {
    c.frames()
        .iter()
        .filter(|f| f.t >= from && f.t <= to)
        .map(|f| f.output.mode)
        .collect()
}

#[test]
fn music_app_plays_after_five_seconds() {
    let mut c = cat();
    c.send(audio(true, false, false), 1.0);
    c.run(9.0);
    assert!(!modes(&c, 0.0, 5.8).contains(&Mode::LISTENING));
    assert_eq!(modes(&c, 6.3, 9.0), BTreeSet::from([Mode::LISTENING]));
}

#[test]
fn browser_audio_counts_without_video_or_call() {
    let mut c = cat();
    c.send(audio(false, true, false), 1.0);
    c.run(8.0);
    assert_eq!(modes(&c, 6.5, 8.0), BTreeSet::from([Mode::LISTENING]));
}

#[test]
fn browser_audio_during_video_or_call_is_not_music() {
    // Review Focus 4
    let mut video = cat();
    video.send(VideoPlayingChanged { on: true }, 0.5);
    video.send(audio(false, true, false), 1.0);
    video.run(10.0);
    assert!(!modes(&video, 0.0, 10.0).contains(&Mode::LISTENING));
    let mut call = cat();
    call.send(audio(false, true, true), 1.0);
    call.run(10.0);
    assert!(!modes(&call, 0.0, 10.0).contains(&Mode::LISTENING));
}

#[test]
fn headphones_sway() {
    let mut c = cat();
    c.send(HeadphonesChanged { on: true }, 0.5);
    c.send(audio(true, false, false), 1.0);
    c.run(9.0);
    assert_eq!(
        modes(&c, 7.0, 9.0),
        BTreeSet::from([Mode::LISTENING_WITH_HEADPHONES])
    );
}

#[test]
fn typing_wins() {
    let mut c = cat();
    c.send(audio(true, false, false), 1.0);
    c.r#type("hello there", 7.0, 0.2);
    c.run(9.0);
    assert!(modes(&c, 7.2, 8.8).contains(&Mode::TYPING));
    assert!(!modes(&c, 7.2, 8.8).contains(&Mode::LISTENING));
}

#[test]
fn classify_the_apps() {
    let own = "app.catav.Catav";
    assert_eq!(
        AudioActivity::classify(&[("com.spotify.client", true, false)], own),
        AudioActivity {
            music_app: true,
            browser: false,
            microphone: false
        }
    );
    assert!(AudioActivity::classify(&[("com.google.Chrome.helper", true, false)], own).browser);
    assert!(AudioActivity::classify(&[("us.zoom.xos", false, true)], own).microphone);
    assert_eq!(
        AudioActivity::classify(&[(own, true, false)], own),
        AudioActivity::NONE
    );
    assert_eq!(
        AudioActivity::classify(&[("com.apple.podcasts", true, false)], own),
        AudioActivity::NONE
    );
}

/// The video sensor runs for Music too, so a browser video is never mistaken for music with Popcorn off.
#[test]
fn video_is_watched_for_music_too() {
    let mut s = ModuleSettings::new();
    s.set_on(ModuleID::POPCORN, false);
    s.set_on(ModuleID::MUSIC, true);
    assert!(VideoSense::wanted(&s));
    s.set_on(ModuleID::MUSIC, false);
    assert!(!VideoSense::wanted(&s));
    s.set_on(ModuleID::POPCORN, true);
    assert!(VideoSense::wanted(&s));
}

/// Hours of music shouldn't run the cat at 60 fps: a slow bob is smooth at the calm rate.
#[test]
fn listening_runs_calm() {
    for mode in [Mode::LISTENING, Mode::LISTENING_WITH_HEADPHONES] {
        let rate = BehaviorCatalog::standard()
            .modes()
            .resolved(mode)
            .get::<FrameRatePreference>();
        assert!(
            rate.preferred <= FrameRatePreference::CALM.preferred,
            "{mode}"
        );
    }
}
