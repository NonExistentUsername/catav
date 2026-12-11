//! Each switchable module in a 90 s scene that exercises it, switched off at 30 s and on at
//! 60 s, in Settings' order (`BehaviorCatalog::SETTINGS_RANKING`).

use super::scenario::{
    ModuleScenario, PANGRAM, Subject, amsterdam, music_app, sense, shortcut, switched, taps_every,
};
use super::support::events::{GoldenEvent, GoldenScenarios, Timed};
use catav_core::behavior::activity::Activity;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::input::key_event::ModifierSet;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::modules::battery::battery_fact::BatteryChanged;
use catav_core::modules::dozing::dozing_module::DozingModule;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_changed::KeyboardBacklightChanged;
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use catav_core::modules::welcome_back::welcome_back_fact::MacSlept;

/// A 90 s scene on `base` with `events`, where `module` is off from 30 s and on again from 60 s.
pub fn toggled(base: BrainConfig, module: ModuleID, events: Vec<Timed>) -> ModuleScenario {
    let mut all = events;
    all.push((30.0, GoldenEvent::Config(switched(&base, module, false))));
    all.push((60.0, GoldenEvent::Config(switched(&base, module, true))));
    ModuleScenario::new(90.0, 5.0)
        .with_config(base)
        .with_events(all)
}

pub fn sleep_toggled() -> ModuleScenario {
    let mut base = BrainConfig::new();
    base.set_sleep_delay(20.0);
    toggled(base, ModuleID::SLEEP, vec![]).showing(vec![
        Subject::Mode(Mode::ASLEEP),
        Subject::Gesture(Gesture::gentle_wake()),
    ])
}

pub fn routines_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::ROUTINES,
        vec![
            (10.0, GoldenEvent::Force(Activity::eat_meal())),
            (65.0, GoldenEvent::Force(Activity::litter_trip())),
        ],
    )
    .showing(vec![
        Subject::Prop(PropID::FOOD_BOWL),
        Subject::Prop(PropID::LITTER_PUFFS),
    ])
}

pub fn welcome_back_toggled() -> ModuleScenario {
    let mut base = BrainConfig::new();
    base.set_sleep_delay(10.0);
    let mut events: Vec<Timed> = vec![];
    for t in [15.0, 40.0, 65.0] {
        events.push((t, sense(MacSlept { duration: 10800.0 })));
    }
    for t in [20.0, 50.0, 75.0] {
        events.extend(GoldenScenarios::tap(KeyCode::J, "j", t));
    }
    toggled(base, ModuleID::WELCOME_BACK, events).showing(vec![
        Subject::Gesture(Gesture::welcome_back()),
        Subject::Gesture(Gesture::startle()),
    ])
}

pub fn idle_life_toggled() -> ModuleScenario {
    toggled(BrainConfig::new(), ModuleID::IDLE_LIFE, vec![]).showing(vec![
        Subject::Activity(Activity::tail_curl()),
        Subject::Activity(Activity::stretch()),
        Subject::Activity(Activity::slow_blink()),
    ])
}

pub fn petting_toggled() -> ModuleScenario {
    let mut events = GoldenScenarios::strokes(5.0, 25.0);
    events.extend(GoldenScenarios::strokes(35.0, 55.0));
    events.extend(GoldenScenarios::strokes(65.0, 85.0));
    toggled(BrainConfig::new(), ModuleID::PETTING, events)
        .showing(vec![Subject::Mode(Mode::PETTING)])
}

pub fn reactions_toggled() -> ModuleScenario {
    let mut events: Vec<Timed> = vec![];
    for b in [0.0, 30.0, 60.0] {
        events.extend(shortcut(
            KeyCode::COMMAND,
            ModifierSet::COMMAND,
            KeyCode::C,
            "c",
            b + 5.0,
        ));
        events.extend(GoldenScenarios::tap(KeyCode::RETURN, "\r", b + 10.0));
        for i in 0..6 {
            events.extend(GoldenScenarios::tap(
                KeyCode::DELETE,
                "\u{7f}",
                b + 15.0 + (i as f64) * 0.3,
            ));
        }
    }
    toggled(BrainConfig::new(), ModuleID::REACTIONS, events).showing(vec![
        Subject::Gesture(Gesture::pick_up_chip()),
        Subject::Gesture(Gesture::enter_tap()),
        Subject::Gesture(Gesture::ears_flat()),
        Subject::Prop(PropID::COPY_CHIP),
    ])
}

pub fn dozing_toggled() -> ModuleScenario {
    let mut base = BrainConfig::new();
    base.modules.set(DozingModule::AFTER, 20.0);
    let text = PANGRAM.repeat(9);
    toggled(
        base,
        ModuleID::DOZING,
        GoldenScenarios::r#type(&text[..357], 1.0, 0.25),
    )
    .showing(vec![
        Subject::Mode(Mode::DOZING_AT_KEYS),
        Subject::Gesture(Gesture::caught_napping()),
    ])
}

pub fn break_reminders_toggled() -> ModuleScenario {
    let mut base = BrainConfig::new();
    base.set_break_reminder(Some(10.0));
    toggled(
        base,
        ModuleID::BREAK_REMINDERS,
        taps_every(KeyCode::A, "a", 1.0, 90.0, 1.0),
    )
    .showing(vec![Subject::Mode(Mode::BREAK_NUDGE)])
}

pub fn popcorn_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::POPCORN,
        vec![(1.0, sense(VideoPlayingChanged { on: true }))],
    )
    .showing(vec![
        Subject::Mode(Mode::WATCHING_VIDEO),
        Subject::Prop(PropID::POPCORN_BUCKET),
        Subject::Activity(Activity::eat_popcorn()),
    ])
}

pub fn headphones_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::HEADPHONES,
        vec![
            (5.0, sense(HeadphonesChanged { on: true })),
            (75.0, sense(HeadphonesChanged { on: false })),
            (80.0, sense(HeadphonesChanged { on: true })),
        ],
    )
    .showing(vec![
        Subject::Gesture(Gesture::put_on_headphones()),
        Subject::Prop(PropID::HEADPHONES),
    ])
}

pub fn music_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::MUSIC,
        vec![(1.0, music_app())],
    )
    .showing(vec![Subject::Mode(Mode::LISTENING)])
}

pub fn battery_toggled() -> ModuleScenario {
    let low = |charging| {
        sense(BatteryChanged {
            level: Some(0.15),
            charging,
        })
    };
    toggled(
        BrainConfig::new(),
        ModuleID::BATTERY,
        vec![
            (1.0, low(false)),
            (40.0, low(true)),
            (65.0, low(false)),
            (75.0, low(true)),
        ],
    )
    .showing(vec![
        Subject::Mode(Mode::BATTERY_LOW),
        Subject::Gesture(Gesture::perk_up()),
        Subject::Prop(PropID::CHARGING_BOLT),
    ])
}

pub fn keyboard_backlight_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::KEYBOARD_BACKLIGHT,
        vec![
            (1.0, sense(KeyboardBacklightChanged { level: Some(0.6) })),
            (65.0, sense(KeyboardBacklightChanged { level: Some(0.4) })),
        ],
    )
    .showing(vec![Subject::Prop(PropID::KEYBOARD_BACKLIGHT)])
}

pub fn night_eyes_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::NIGHT_EYES,
        vec![(0.0, sense(amsterdam(3600.0)))],
    )
    .showing(vec![Subject::Prop(PropID::NIGHT_LIGHT)])
}

pub fn christmas_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::CHRISTMAS,
        vec![(0.0, sense(LocalTime::new(12, 24, 43200.0, false)))],
    )
    .showing(vec![
        Subject::Prop(PropID::SANTA_HAT),
        Subject::Prop(PropID::FALLING_SNOW),
        Subject::Prop(PropID::SETTLED_SNOW),
    ])
}

pub fn new_year_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::NEW_YEAR,
        vec![(0.0, sense(LocalTime::new(12, 31, 86380.0, false)))],
    )
    .showing(vec![
        Subject::Mode(Mode::NEW_YEARS_EVE),
        Subject::Activity(Activity::hold_sparkler()),
        Subject::Prop(PropID::COUNTDOWN),
        Subject::Prop(PropID::SPARKLER),
    ])
}
