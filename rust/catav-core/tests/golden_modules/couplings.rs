//! Where one module's behavior depends on another's state or switch.

use super::scenario::{ModuleScenario, Subject, music_app, sense, switched};
use super::support::events::{GoldenEvent, GoldenScenarios};
use catav_core::behavior::activity::Activity;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::music::music_fact::{AudioActivity, AudioActivityChanged};
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use catav_core::modules::routines::routines_module::RoutinesModule;
use catav_core::modules::welcome_back::welcome_back_fact::MacSlept;

/// A browser plays sound: no music app, no microphone.
fn browser_audio() -> GoldenEvent {
    sense(AudioActivityChanged {
        activity: AudioActivity {
            music_app: false,
            browser: true,
            microphone: false,
        },
    })
}

/// The video and its browser sound start together at 1 s, and the video stops at 20 s.
fn video_with_browser_sound() -> Vec<(f64, GoldenEvent)> {
    vec![
        (1.0, sense(VideoPlayingChanged { on: true })),
        (1.0, browser_audio()),
        (20.0, sense(VideoPlayingChanged { on: false })),
    ]
}

/// Sleeps at 30 s of quiet; a Mac sleep of three hours ends at 40 s; a key is tapped at 45 s.
fn mac_slept_then_key() -> Vec<(f64, GoldenEvent)> {
    let mut events = vec![(40.0, sense(MacSlept { duration: 10800.0 }))];
    events.extend(GoldenScenarios::tap(KeyCode::J, "j", 45.0));
    events
}

fn sleepy() -> BrainConfig {
    let mut config = BrainConfig::new();
    config.set_sleep_delay(30.0);
    config
}

/// Popcorn off, a video and browser sound from 1 s: the cat is listening (from 25 s, why
/// `MusicPlaying`), never watching the video, and no popcorn bucket shows.
pub fn video_with_music_not_popcorn() -> ModuleScenario {
    ModuleScenario::new(35.0, 10.0)
        .with_config(switched(&BrainConfig::new(), ModuleID::POPCORN, false))
        .with_events(video_with_browser_sound())
        .showing(vec![
            Subject::Mode(Mode::LISTENING),
            Subject::Why("MusicPlaying"),
        ])
        .lacking(vec![
            Subject::Mode(Mode::WATCHING_VIDEO),
            Subject::Prop(PropID::POPCORN_BUCKET),
        ])
}

/// Music off, the same video and browser sound: the cat watches the video (4-40 s) with the popcorn
/// bucket and bites, and never listens.
pub fn video_with_popcorn_not_music() -> ModuleScenario {
    ModuleScenario::new(45.0, 5.0)
        .with_config(switched(&BrainConfig::new(), ModuleID::MUSIC, false))
        .with_events(video_with_browser_sound())
        .showing(vec![
            Subject::Mode(Mode::WATCHING_VIDEO),
            Subject::Prop(PropID::POPCORN_BUCKET),
            Subject::Activity(Activity::eat_popcorn()),
        ])
        .lacking(vec![Subject::Mode(Mode::LISTENING)])
}

/// Headphones off, headphones on at 0.5 s, then a music app: the cat listens with its headphones
/// (from 6 s), with no headphones prop and no put-on gesture.
pub fn headphones_off_with_music() -> ModuleScenario {
    ModuleScenario::new(20.0, 10.0)
        .with_config(switched(&BrainConfig::new(), ModuleID::HEADPHONES, false))
        .with_events(vec![
            (0.5, sense(HeadphonesChanged { on: true })),
            (1.0, music_app()),
        ])
        .showing(vec![Subject::Mode(Mode::LISTENING_WITH_HEADPHONES)])
        .lacking(vec![
            Subject::Prop(PropID::HEADPHONES),
            Subject::Gesture(Gesture::put_on_headphones()),
        ])
}

/// Asleep from 30 s, a three-hour Mac sleep ends at 40 s, a key at 45 s: the cat is welcomed back
/// (the `welcomeBack` gesture at 45 s) and is not startled.
pub fn welcome_back_on() -> ModuleScenario {
    ModuleScenario::new(50.0, 5.0)
        .with_config(sleepy())
        .with_events(mac_slept_then_key())
        .showing(vec![
            Subject::Mode(Mode::ASLEEP),
            Subject::Gesture(Gesture::welcome_back()),
        ])
        .lacking(vec![Subject::Gesture(Gesture::startle())])
}

/// The same, with welcome back off: the key at 45 s startles the cat, with no welcome.
pub fn welcome_back_off() -> ModuleScenario {
    ModuleScenario::new(50.0, 5.0)
        .with_config(switched(&sleepy(), ModuleID::WELCOME_BACK, false))
        .with_events(mac_slept_then_key())
        .showing(vec![Subject::Gesture(Gesture::startle())])
        .lacking(vec![Subject::Gesture(Gesture::welcome_back())])
}

/// Routines made frequent (`RoutinesModule::OFTEN` 2), sleep after 30 s, 1600 s at 1 fps: a routine
/// with its wash starts while the cat sleeps (1545 s) and wakes it gently, and the cat is asleep
/// again at 1569 s.
pub fn routine_while_asleep() -> ModuleScenario {
    let mut config = sleepy();
    config.modules.set(RoutinesModule::OFTEN, 2.0);
    ModuleScenario::new(1600.0, 1.0)
        .with_config(config)
        .showing(vec![
            Subject::Mode(Mode::ASLEEP),
            Subject::Mode(Mode::ROUTINE),
            Subject::Activity(Activity::wash()),
            Subject::Gesture(Gesture::gentle_wake()),
        ])
}

/// The clock reads 70 s before midnight on New Year's Eve, and a cat that sleeps after 30 s is woken
/// for it (new year's eve from 40 s). New Year is switched off at 55 s: the cat is asleep again
/// then, with the decorations gone.
pub fn new_year_wake_call_off() -> ModuleScenario {
    let base = sleepy();
    ModuleScenario::new(75.0, 5.0)
        .with_events(vec![
            (0.0, sense(LocalTime::new(12, 31, 86330.0, false))),
            (
                55.0,
                GoldenEvent::Config(switched(&base, ModuleID::NEW_YEAR, false)),
            ),
        ])
        .with_config(base)
        .showing(vec![
            Subject::Mode(Mode::NEW_YEARS_EVE),
            Subject::Gesture(Gesture::gentle_wake()),
            Subject::Mode(Mode::ASLEEP),
            Subject::Why("SleepDue"),
        ])
}
