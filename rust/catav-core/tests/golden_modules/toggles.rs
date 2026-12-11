//! Each switchable module in a 90 s scene that exercises it, switched off at 30 s and on at
//! 60 s, in Settings' order (`BehaviorCatalog::SETTINGS_RANKING`).
//!
//! Every scene names a subject the module causes and requires two things of the trace, in check
//! mode and in record mode alike: the subject is absent while the module is off (after 30 s,
//! before 60 s), and it shows again after the module is switched back on (after 60 s). A
//! re-record therefore refuses a scene whose switch stopped working, in either direction. A scene
//! whose module does not come back within it says so with `without_returning`, and why.
//!
//! What today's code does that the moments step is expected to change (`breaks.rs` has the
//! other half):
//! - `breakRemindersToggled` shows no nudge after the module is back on at 60 s, though the keys
//!   keep coming every second. The scene pins that absence, so the step that changes it edits
//!   the scene.
//! - `reactionsToggled` resumes through the copy chip, the enter tap and the flattened ears. The
//!   chip is back at 65 s without a `pickUpChip` gesture: that shows only at 5 s.
//! - `headphonesToggled` has the headphones back at 60 s without a `putOnHeadphones` gesture,
//!   because the headphones were on all along. The gesture shows at 5 s and at 80 s.
//! - `batteryToggled` shows `drowsy` from 60 s and never `batteryLow` again: the drowsy cat
//!   outranks a low battery, so only the charging bolt, at 75 s, shows the module is back.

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

/// `subject` on the lines after `from` and before `to`.
fn between(from: f64, to: f64, subject: Subject) -> Subject {
    Subject::Between(from, to, Box::new(subject))
}

/// `subject` on the lines before the module is switched off at 30 s.
fn before_off(subject: Subject) -> Subject {
    between(-1.0, 30.0, subject)
}

/// A 90 s scene on `base` with `events`, where `module` is off from 30 s and on again from 60 s.
fn switching(base: BrainConfig, module: ModuleID, events: Vec<Timed>) -> ModuleScenario {
    let mut all = events;
    all.push((30.0, GoldenEvent::Config(switched(&base, module, false))));
    all.push((60.0, GoldenEvent::Config(switched(&base, module, true))));
    ModuleScenario::new(90.0, 5.0)
        .with_config(base)
        .with_events(all)
}

/// The scene `switching` builds, plus the two checks on the switch: `off` is absent while the
/// module is off, and `on` shows once it is switched back on.
pub fn toggled(
    base: BrainConfig,
    module: ModuleID,
    events: Vec<Timed>,
    off: Subject,
    on: Subject,
) -> ModuleScenario {
    switching(base, module, events)
        .showing(vec![between(60.0, f64::INFINITY, on)])
        .lacking(vec![between(30.0, 60.0, off)])
}

/// Like `toggled`, for a module that today does not come back within the scene: `off` stays absent
/// from 30 s to the end, and `reason` says why.
pub fn without_returning(
    base: BrainConfig,
    module: ModuleID,
    events: Vec<Timed>,
    off: Subject,
    reason: &'static str,
) -> ModuleScenario {
    switching(base, module, events)
        .lacking(vec![between(30.0, f64::INFINITY, off)])
        .excepting(reason)
}

/// Sleep off from 30 s: the cat is woken (gentleWake) and stays up; it is asleep again after 60 s.
pub fn sleep_toggled() -> ModuleScenario {
    let mut base = BrainConfig::new();
    base.set_sleep_delay(20.0);
    toggled(
        base,
        ModuleID::SLEEP,
        vec![],
        Subject::Mode(Mode::ASLEEP),
        Subject::Mode(Mode::ASLEEP),
    )
    .showing(vec![
        before_off(Subject::Mode(Mode::ASLEEP)),
        Subject::Gesture(Gesture::gentle_wake()),
    ])
}

/// Routines off from 30 s: a litter trip forced at 65 s, after the module is back, shows its
/// puffs (a meal forced at 10 s shows the food bowl before). Nothing forces a routine while it
/// is off, so that half only holds the puffs back from 30 s to 60 s.
pub fn routines_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::ROUTINES,
        vec![
            (10.0, GoldenEvent::Force(Activity::eat_meal())),
            (65.0, GoldenEvent::Force(Activity::litter_trip())),
        ],
        Subject::Prop(PropID::LITTER_PUFFS),
        Subject::Prop(PropID::LITTER_PUFFS),
    )
    .showing(vec![Subject::Prop(PropID::FOOD_BOWL)])
}

/// Welcome back off from 30 s: a key after a Mac sleep at 50 s startles the cat instead of
/// welcoming it; the welcome (at 20 s and 75 s) is back after 60 s.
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
    toggled(
        base,
        ModuleID::WELCOME_BACK,
        events,
        Subject::Gesture(Gesture::welcome_back()),
        Subject::Gesture(Gesture::welcome_back()),
    )
    .showing(vec![
        before_off(Subject::Gesture(Gesture::welcome_back())),
        Subject::Gesture(Gesture::startle()),
    ])
}

/// Idle life off from 30 s: no tail curl, stretch, slow blink or ear twitch from 30 s to 60 s. The
/// slow blink at 60 s is the switch's own tick and does not count; the ear twitch at 84.6 s is the
/// first sign of life after.
pub fn idle_life_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::IDLE_LIFE,
        vec![],
        Subject::Any(vec![
            Subject::Activity(Activity::tail_curl()),
            Subject::Activity(Activity::stretch()),
            Subject::Activity(Activity::slow_blink()),
            Subject::Activity(Activity::ear_twitch()),
        ]),
        Subject::Activity(Activity::ear_twitch()),
    )
    .showing(vec![
        Subject::Activity(Activity::tail_curl()),
        Subject::Activity(Activity::stretch()),
    ])
}

/// Petting off from 30 s: strokes at 35-55 s do not pet the cat; strokes at 5-25 s and 65-85 s do.
pub fn petting_toggled() -> ModuleScenario {
    let mut events = GoldenScenarios::strokes(5.0, 25.0);
    events.extend(GoldenScenarios::strokes(35.0, 55.0));
    events.extend(GoldenScenarios::strokes(65.0, 85.0));
    toggled(
        BrainConfig::new(),
        ModuleID::PETTING,
        events,
        Subject::Mode(Mode::PETTING),
        Subject::Mode(Mode::PETTING),
    )
    .showing(vec![before_off(Subject::Mode(Mode::PETTING))])
}

/// Reactions off from 30 s: a copy, an enter and six deletes, repeated at 0, 30 and 60 s. With the
/// module off (the 30 s round) there is no chip, no enter tap and no flattened ears. They are back
/// in the 60 s round, the chip without its `pickUpChip` gesture.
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
    toggled(
        BrainConfig::new(),
        ModuleID::REACTIONS,
        events,
        Subject::Any(vec![
            Subject::Gesture(Gesture::enter_tap()),
            Subject::Gesture(Gesture::ears_flat()),
            Subject::Prop(PropID::COPY_CHIP),
        ]),
        Subject::Gesture(Gesture::enter_tap()),
    )
    .showing(vec![
        before_off(Subject::Gesture(Gesture::enter_tap())),
        Subject::Gesture(Gesture::pick_up_chip()),
        Subject::Gesture(Gesture::ears_flat()),
        Subject::Prop(PropID::COPY_CHIP),
    ])
}

/// Dozing off from 30 s: the cat that dozed at the keys (from 21 s) is caught napping at 30 s and
/// does not doze until after 60 s, with the typing going on throughout.
pub fn dozing_toggled() -> ModuleScenario {
    let mut base = BrainConfig::new();
    base.modules.set(DozingModule::AFTER, 20.0);
    let text = PANGRAM.repeat(9);
    toggled(
        base,
        ModuleID::DOZING,
        GoldenScenarios::r#type(&text[..357], 1.0, 0.25),
        Subject::Mode(Mode::DOZING_AT_KEYS),
        Subject::Mode(Mode::DOZING_AT_KEYS),
    )
    .showing(vec![
        before_off(Subject::Mode(Mode::DOZING_AT_KEYS)),
        Subject::Gesture(Gesture::caught_napping()),
    ])
}

/// Break reminders off from 30 s, a key every second: the nudge shows from 11 s to 30 s. It does
/// not come back after 60 s, though the keys go on. Today's behavior, recorded as it is: the
/// moments step is expected to change it, and then this scene with it.
pub fn break_reminders_toggled() -> ModuleScenario {
    let mut base = BrainConfig::new();
    base.set_break_reminder(Some(10.0));
    without_returning(
        base,
        ModuleID::BREAK_REMINDERS,
        taps_every(KeyCode::A, "a", 1.0, 90.0, 1.0),
        Subject::Mode(Mode::BREAK_NUDGE),
        "no nudge falls due after the module is back on at 60 s, with the typing unbroken",
    )
    .showing(vec![Subject::Mode(Mode::BREAK_NUDGE)])
}

/// Popcorn off from 30 s: the video that plays from 1 s has the cat watching (bucket, bites) until
/// 30 s, idle until 60 s, and watching again with the first bite at 60 s.
pub fn popcorn_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::POPCORN,
        vec![(1.0, sense(VideoPlayingChanged { on: true }))],
        Subject::Mode(Mode::WATCHING_VIDEO),
        Subject::Mode(Mode::WATCHING_VIDEO),
    )
    .showing(vec![
        before_off(Subject::Mode(Mode::WATCHING_VIDEO)),
        Subject::Prop(PropID::POPCORN_BUCKET),
        Subject::Activity(Activity::eat_popcorn()),
    ])
}

/// Headphones off from 30 s: the headphones put on at 5 s show until 30 s, are gone until 60 s and
/// are back at 60 s with no new gesture (they were on all along). Off at 75 s and on at 80 s, the
/// gesture shows again.
pub fn headphones_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::HEADPHONES,
        vec![
            (5.0, sense(HeadphonesChanged { on: true })),
            (75.0, sense(HeadphonesChanged { on: false })),
            (80.0, sense(HeadphonesChanged { on: true })),
        ],
        Subject::Prop(PropID::HEADPHONES),
        Subject::Prop(PropID::HEADPHONES),
    )
    .showing(vec![
        before_off(Subject::Prop(PropID::HEADPHONES)),
        Subject::Gesture(Gesture::put_on_headphones()),
    ])
}

/// Music off from 30 s: the music app that starts at 1 s has the cat listening until 30 s, not
/// listening until 60 s, and listening again after.
pub fn music_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::MUSIC,
        vec![(1.0, music_app())],
        Subject::Mode(Mode::LISTENING),
        Subject::Mode(Mode::LISTENING),
    )
    .showing(vec![before_off(Subject::Mode(Mode::LISTENING))])
}

/// Battery off from 30 s: a low battery (15%) shows `batteryLow` until 30 s. Plugging in at 40 s
/// shows nothing while the module is off. Unplugged at 65 s does not bring `batteryLow` back (the
/// cat is drowsy from 60 s and that outranks it); plugged in again at 75 s, the perk-up and the
/// charging bolt show.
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
        Subject::Any(vec![
            Subject::Mode(Mode::BATTERY_LOW),
            Subject::Prop(PropID::CHARGING_BOLT),
        ]),
        Subject::Prop(PropID::CHARGING_BOLT),
    )
    .showing(vec![
        Subject::Mode(Mode::BATTERY_LOW),
        Subject::Gesture(Gesture::perk_up()),
    ])
}

/// Keyboard backlight off from 30 s: the 60% backlight from 1 s shows until 30 s, nothing shows
/// until 60 s, and the level reported at 65 s (40%) shows after.
pub fn keyboard_backlight_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::KEYBOARD_BACKLIGHT,
        vec![
            (1.0, sense(KeyboardBacklightChanged { level: Some(0.6) })),
            (65.0, sense(KeyboardBacklightChanged { level: Some(0.4) })),
        ],
        Subject::Prop(PropID::KEYBOARD_BACKLIGHT),
        Subject::Prop(PropID::KEYBOARD_BACKLIGHT),
    )
    .showing(vec![before_off(Subject::Prop(PropID::KEYBOARD_BACKLIGHT))])
}

/// Night eyes off from 30 s: at 1 a.m. in Amsterdam the night light shows from 0 s to 30 s, is gone
/// until 60 s and is back after.
pub fn night_eyes_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::NIGHT_EYES,
        vec![(0.0, sense(amsterdam(3600.0)))],
        Subject::Prop(PropID::NIGHT_LIGHT),
        Subject::Prop(PropID::NIGHT_LIGHT),
    )
    .showing(vec![before_off(Subject::Prop(PropID::NIGHT_LIGHT))])
}

/// Christmas off from 30 s: on Christmas Eve the hat, falling snow and settled snow show until
/// 30 s, are gone until 60 s and are back after (the settled snow starts again from 0.1).
pub fn christmas_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::CHRISTMAS,
        vec![(0.0, sense(LocalTime::new(12, 24, 43200.0, false)))],
        Subject::Any(vec![
            Subject::Prop(PropID::SANTA_HAT),
            Subject::Prop(PropID::FALLING_SNOW),
            Subject::Prop(PropID::SETTLED_SNOW),
        ]),
        Subject::Prop(PropID::SANTA_HAT),
    )
    .showing(vec![
        before_off(Subject::Prop(PropID::SANTA_HAT)),
        Subject::Prop(PropID::FALLING_SNOW),
        Subject::Prop(PropID::SETTLED_SNOW),
    ])
}

/// New Year off from 30 s: ten seconds before midnight the countdown (10-20 s) and the sparkler
/// (20-30 s) show, idle from 30 s to 60 s, then new year's eve again (60-80 s) without a second
/// sparkler; the cat is drowsy from 80 s.
pub fn new_year_toggled() -> ModuleScenario {
    toggled(
        BrainConfig::new(),
        ModuleID::NEW_YEAR,
        vec![(0.0, sense(LocalTime::new(12, 31, 86380.0, false)))],
        Subject::Mode(Mode::NEW_YEARS_EVE),
        Subject::Mode(Mode::NEW_YEARS_EVE),
    )
    .showing(vec![
        before_off(Subject::Mode(Mode::NEW_YEARS_EVE)),
        Subject::Activity(Activity::hold_sparkler()),
        Subject::Prop(PropID::COUNTDOWN),
        Subject::Prop(PropID::SPARKLER),
    ])
}
