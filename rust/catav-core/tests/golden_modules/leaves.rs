//! The leaves the golden traces never enter.

use super::scenario::{ModuleScenario, PANGRAM, Subject, music_app, sense};
use super::support::events::GoldenScenarios;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::modules::battery::battery_fact::BatteryChanged;
use catav_core::modules::dozing::dozing_module::DozingModule;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::music::music_fact::{AudioActivity, AudioActivityChanged};
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use catav_core::modules::routines::routines_module::RoutinesModule;

/// A battery at 7% and not charging: the cat goes `batteryFlat` (why `BatteryNearlyEmpty`).
pub fn battery_flat() -> ModuleScenario {
    ModuleScenario::new(10.0, 10.0)
        .with_events(vec![(
            1.0,
            sense(BatteryChanged {
                level: Some(0.07),
                charging: false,
            }),
        )])
        .showing(vec![
            Subject::Mode(Mode::BATTERY_FLAT),
            Subject::Why("BatteryNearlyEmpty"),
        ])
}

/// Typing for half a minute with the dozing delay at 20 s: the cat nods off at the keys, and
/// wakes with a caught-napping gesture on the next key.
pub fn dozing_at_keys() -> ModuleScenario {
    let mut config = BrainConfig::new();
    config.modules.set(DozingModule::AFTER, 20.0);
    ModuleScenario::new(36.0, 10.0)
        .with_config(config)
        .with_events(GoldenScenarios::r#type(
            &PANGRAM.repeat(3)[..117],
            1.0,
            0.25,
        ))
        .showing(vec![
            Subject::Mode(Mode::DOZING_AT_KEYS),
            Subject::Why("DozingNow"),
            Subject::Gesture(Gesture::caught_napping()),
        ])
}

/// A video starts playing: the cat settles with a popcorn bucket and eats from it.
pub fn watching_video() -> ModuleScenario {
    ModuleScenario::new(40.0, 10.0)
        .with_events(vec![(1.0, sense(VideoPlayingChanged { on: true }))])
        .showing(vec![
            Subject::Mode(Mode::WATCHING_VIDEO),
            Subject::Prop(PropID::POPCORN_BUCKET),
            Subject::Activity(Activity::eat_popcorn()),
        ])
}

/// Thirty-five seconds before midnight on 31 December: the countdown, then the sparkler and
/// the fireworks at midnight.
pub fn new_years_eve() -> ModuleScenario {
    ModuleScenario::new(100.0, 5.0)
        .with_events(vec![(0.0, sense(LocalTime::new(12, 31, 86365.0, false)))])
        .showing(vec![
            Subject::Mode(Mode::NEW_YEARS_EVE),
            Subject::Why("MidnightNear"),
            Subject::Activity(Activity::hold_sparkler()),
            Subject::Prop(PropID::COUNTDOWN),
            Subject::Prop(PropID::SPARKLER),
            Subject::Prop(PropID::FIREWORKS),
        ])
}

/// A drowsy cat with routines set to often: a routine falls due and the cat bats a paper clip.
pub fn routine() -> ModuleScenario {
    let mut config = BrainConfig::new();
    config.set_sleep_delay(3600.0);
    config.modules.set(RoutinesModule::OFTEN, 2.0);
    ModuleScenario::new(110.0, 5.0)
        .with_config(config)
        .showing(vec![
            Subject::Mode(Mode::ROUTINE),
            Subject::Why("RoutineDue"),
            Subject::Activity(Activity::bat_paper_clip()),
            Subject::Prop(PropID::PAPER_CLIP),
        ])
}

/// The battery drops to 15 percent, then is plugged in: the cat droops, then perks up at the
/// charging bolt.
pub fn battery_low() -> ModuleScenario {
    ModuleScenario::new(15.0, 10.0)
        .with_events(vec![
            (
                1.0,
                sense(BatteryChanged {
                    level: Some(0.15),
                    charging: false,
                }),
            ),
            (
                10.0,
                sense(BatteryChanged {
                    level: Some(0.15),
                    charging: true,
                }),
            ),
        ])
        .showing(vec![
            Subject::Mode(Mode::BATTERY_LOW),
            Subject::Gesture(Gesture::perk_up()),
            Subject::Prop(PropID::CHARGING_BOLT),
        ])
}

/// Music from a music app, then silence: the cat settles into listening and stops when it ends.
pub fn listening() -> ModuleScenario {
    ModuleScenario::new(25.0, 10.0)
        .with_events(vec![
            (1.0, music_app()),
            (
                20.0,
                sense(AudioActivityChanged {
                    activity: AudioActivity::NONE,
                }),
            ),
        ])
        .showing(vec![
            Subject::Mode(Mode::LISTENING),
            Subject::Why("MusicPlaying"),
        ])
}

/// Music in the person's headphones: the cat wears its own pair and sways with its eyes closed.
pub fn listening_with_headphones() -> ModuleScenario {
    ModuleScenario::new(20.0, 10.0)
        .with_events(vec![
            (0.5, sense(HeadphonesChanged { on: true })),
            (1.0, music_app()),
        ])
        .showing(vec![
            Subject::Mode(Mode::LISTENING_WITH_HEADPHONES),
            Subject::Gesture(Gesture::put_on_headphones()),
            Subject::Prop(PropID::HEADPHONES),
        ])
}
