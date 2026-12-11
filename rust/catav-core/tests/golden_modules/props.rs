//! The props: when each shows, its fill and its variant.

use super::scenario::{ModuleScenario, Subject, amsterdam, sense, shortcut};
use super::support::events::{GoldenEvent, GoldenScenarios, Timed};
use catav_core::behavior::activity::Activity;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::behavior::senses::sun::{Sun, SunDay};
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::modules::battery::battery_fact::BatteryChanged;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_changed::KeyboardBacklightChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;

/// A key pressed with Caps Lock on, held for 0.07 s.
fn caps_letter(code: KeyCode, chars: &str, t: f64) -> Vec<Timed> {
    let key = |kind: KeyEventKind, time: f64| {
        let mut e = KeyEvent::new(kind, code, time);
        e.characters = chars.to_string();
        e.modifiers = ModifierSet::CAPS_LOCK;
        (time, GoldenEvent::Key(e))
    };
    vec![key(KeyEventKind::Down, t), key(KeyEventKind::Up, t + 0.07)]
}

/// A winter video: the cat watches with a mug of tea, and sips from it.
pub fn tea() -> ModuleScenario {
    ModuleScenario::new(40.0, 10.0)
        .with_events(vec![
            (0.0, sense(LocalTime::new(12, 10, 43200.0, false))),
            (1.0, sense(VideoPlayingChanged { on: true })),
        ])
        .showing(vec![
            Subject::Mode(Mode::WATCHING_VIDEO),
            Subject::Prop(PropID::TEA_MUG),
            Subject::Activity(Activity::sip_tea()),
        ])
        .lacking(vec![Subject::Prop(PropID::POPCORN_BUCKET)])
}

/// Five minutes of video: the bucket runs out and the cat refills it.
pub fn popcorn_refill() -> ModuleScenario {
    ModuleScenario::new(310.0, 2.0)
        .with_events(vec![(1.0, sense(VideoPlayingChanged { on: true }))])
        .showing(vec![
            Subject::Activity(Activity::refill_popcorn()),
            Subject::Prop(PropID::POPCORN_BUCKET),
        ])
}

/// Christmas Eve: the hat, the falling snow and the snow that settles.
pub fn santa_hat_and_snow() -> ModuleScenario {
    ModuleScenario::new(20.0, 10.0)
        .with_events(vec![(0.0, sense(LocalTime::new(12, 24, 43200.0, false)))])
        .showing(vec![
            Subject::Prop(PropID::SANTA_HAT),
            Subject::Prop(PropID::FALLING_SNOW),
            Subject::Prop(PropID::SETTLED_SNOW),
        ])
}

/// December 28 with the garland's colors and light mode chosen: the variant carries both.
pub fn new_year_decorations() -> ModuleScenario {
    let mut config = BrainConfig::new();
    config.modules.set(NewYearModule::COLORS, 3.0);
    config.modules.set(NewYearModule::LIGHT_MODE, 5.0);
    ModuleScenario::new(10.0, 10.0)
        .with_config(config)
        .with_events(vec![(0.0, sense(LocalTime::new(12, 28, 43200.0, false)))])
        .showing(vec![
            Subject::Prop(PropID::GARLAND),
            Subject::Prop(PropID::HOLIDAY_SCARF),
        ])
        .lacking(vec![Subject::Prop(PropID::FIREWORKS)])
}

/// The backlight's level, then its mode: Auto follows the level, Custom a set brightness, Off
/// nothing.
pub fn keyboard_backlight() -> ModuleScenario {
    let mut custom = BrainConfig::new();
    custom.modules.set(KeyboardBacklightModule::MODE, 2.0);
    custom.modules.set(KeyboardBacklightModule::BRIGHTNESS, 0.8);
    let mut off = BrainConfig::new();
    off.modules.set(KeyboardBacklightModule::MODE, 1.0);
    ModuleScenario::new(20.0, 10.0)
        .with_events(vec![
            (1.0, sense(KeyboardBacklightChanged { level: Some(0.5) })),
            (5.0, sense(KeyboardBacklightChanged { level: Some(0.0) })),
            (8.0, GoldenEvent::Config(custom)),
            (12.0, GoldenEvent::Config(off)),
            (16.0, GoldenEvent::Config(BrainConfig::new())),
            (17.0, sense(KeyboardBacklightChanged { level: Some(0.3) })),
        ])
        .showing(vec![Subject::Prop(PropID::KEYBOARD_BACKLIGHT)])
}

/// Plugged in: the first reading is only a baseline, the second plug-in perks the cat up.
pub fn charging_bolt() -> ModuleScenario {
    let battery = |charging| {
        sense(BatteryChanged {
            level: Some(0.5),
            charging,
        })
    };
    ModuleScenario::new(9.0, 10.0)
        .with_events(vec![
            (1.0, battery(true)),
            (3.0, battery(false)),
            (5.0, battery(true)),
        ])
        .showing(vec![
            Subject::Gesture(Gesture::perk_up()),
            Subject::Prop(PropID::CHARGING_BOLT),
        ])
}

/// Sunset, then deep night, then noon: the night light rises, holds and goes.
pub fn night_light() -> ModuleScenario {
    let sunset = match Sun::day(6, 21, 7200.0, 52.37, 4.90) {
        SunDay::Normal { sunset, .. } => sunset,
        _ => panic!("Amsterdam has a sunset on June 21"),
    };
    ModuleScenario::new(20.0, 10.0)
        .with_events(vec![
            (0.0, sense(amsterdam(sunset))),
            (10.0, sense(amsterdam(3600.0))),
            (15.0, sense(amsterdam(43200.0))),
        ])
        .showing(vec![Subject::Prop(PropID::NIGHT_LIGHT)])
}

/// Headphones go on and come off.
pub fn headphones() -> ModuleScenario {
    ModuleScenario::new(10.0, 10.0)
        .with_events(vec![
            (1.0, sense(HeadphonesChanged { on: true })),
            (8.0, sense(HeadphonesChanged { on: false })),
        ])
        .showing(vec![
            Subject::Gesture(Gesture::put_on_headphones()),
            Subject::Prop(PropID::HEADPHONES),
        ])
}

/// Copy, paste, copy again: the chip appears, is patted into a ripple, and the second copy's
/// chip stays for the minute's hold.
pub fn copy_chip() -> ModuleScenario {
    let mut events = shortcut(KeyCode::COMMAND, ModifierSet::COMMAND, KeyCode::C, "c", 1.0);
    events.extend(shortcut(
        KeyCode::COMMAND,
        ModifierSet::COMMAND,
        KeyCode::V,
        "v",
        4.0,
    ));
    events.extend(shortcut(
        KeyCode::COMMAND,
        ModifierSet::COMMAND,
        KeyCode::C,
        "c",
        6.0,
    ));
    ModuleScenario::new(70.0, 5.0)
        .with_events(events)
        .showing(vec![
            Subject::Gesture(Gesture::pick_up_chip()),
            Subject::Gesture(Gesture::pat_chip()),
            Subject::Prop(PropID::COPY_CHIP),
            Subject::Prop(PropID::PASTE_RIPPLE),
        ])
}

/// Caps Lock on, three capital letters, Caps Lock off.
pub fn caps_lock_light() -> ModuleScenario {
    let mut events = vec![GoldenScenarios::flags(
        KeyCode::CAPS_LOCK,
        true,
        ModifierSet::CAPS_LOCK,
        1.0,
    )];
    events.extend(caps_letter(KeyCode::A, "A", 2.0));
    events.extend(caps_letter(KeyCode::B, "B", 2.3));
    events.extend(caps_letter(KeyCode::C, "C", 2.6));
    events.push(GoldenScenarios::flags(
        KeyCode::CAPS_LOCK,
        false,
        ModifierSet::EMPTY,
        6.0,
    ));
    ModuleScenario::new(10.0, 10.0)
        .with_events(events)
        .showing(vec![
            Subject::Prop(PropID::CAPS_LOCK_LIGHT),
            Subject::Gesture(Gesture::caps_shout()),
        ])
}

/// The routines' props: a meal, a nap that holds against a litter trip, a key that wakes the
/// cat, the paper clip and a litter trip of its own.
pub fn routine_props() -> ModuleScenario {
    let mut events = vec![
        (1.0, GoldenEvent::Force(Activity::eat_meal())),
        (32.0, GoldenEvent::Nap),
        (35.0, GoldenEvent::Force(Activity::litter_trip())),
    ];
    events.extend(GoldenScenarios::tap(KeyCode::J, "j", 45.0));
    events.push((50.0, GoldenEvent::Force(Activity::bat_paper_clip())));
    events.push((66.0, GoldenEvent::Force(Activity::litter_trip())));
    ModuleScenario::new(85.0, 5.0)
        .with_events(events)
        .showing(vec![
            Subject::Prop(PropID::FOOD_BOWL),
            Subject::Prop(PropID::LITTER_PUFFS),
            Subject::Prop(PropID::PAPER_CLIP),
            Subject::Why("NapInForce"),
            Subject::Redirect(Activity::litter_trip()),
        ])
}
