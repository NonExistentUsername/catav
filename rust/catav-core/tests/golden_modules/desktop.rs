//! The cat as the desktop ships it on Linux.

use super::scenario::{ModuleScenario, Subject, music_app, sense, shortcut};
use super::support::events::GoldenScenarios;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::props::PropID;
use catav_core::input::key_event::ModifierSet;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_core::modules::battery::battery_fact::BatteryChanged;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_changed::KeyboardBacklightChanged;
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use catav_core::platform::{Availability, Platform};

/// What the desktop serves on Linux with a sound server:
/// `catav_shell::app::Desktop::unavailable()` (`catav-shell/src/app.rs:45-51`, and
/// `catav-desktop/src/senses/headphones.rs:46-52` with `pactl` found), which catav-core's tests
/// can't reach. The shell's own tests pin its list.
pub fn linux_availability() -> Availability {
    Availability::without([
        ModuleID::KEYBOARD_BACKLIGHT,
        ModuleID::POPCORN,
        ModuleID::MUSIC,
    ])
}

impl ModuleScenario {
    /// The desktop's catalog with the Linux availability, the PC keyboard and Ctrl shortcuts.
    pub fn desktop(duration: f64, fps: f64) -> ModuleScenario {
        let mut s = ModuleScenario::new(duration, fps);
        s.catalog = BehaviorCatalog::standard_on(Platform::Desktop, linux_availability());
        s.layout = PhysicalLayout::PcAnsi;
        s.config = BrainConfig::for_platform(Platform::Desktop);
        s
    }
}

pub fn desktop_linux() -> ModuleScenario {
    let mut events = shortcut(KeyCode::CONTROL, ModifierSet::CONTROL, KeyCode::C, "c", 1.0);
    events.extend(GoldenScenarios::r#type("hello", 3.0, 0.15));
    events.extend([
        (8.0, sense(VideoPlayingChanged { on: true })),
        (9.0, music_app()),
        (10.0, sense(KeyboardBacklightChanged { level: Some(0.7) })),
        (15.0, sense(HeadphonesChanged { on: true })),
        (
            25.0,
            sense(BatteryChanged {
                level: Some(0.15),
                charging: false,
            }),
        ),
        (
            40.0,
            sense(BatteryChanged {
                level: Some(0.15),
                charging: true,
            }),
        ),
    ]);
    ModuleScenario::desktop(60.0, 5.0)
        .with_events(events)
        .showing(vec![
            Subject::Gesture(Gesture::pick_up_chip()),
            Subject::Prop(PropID::COPY_CHIP),
            Subject::Gesture(Gesture::put_on_headphones()),
            Subject::Prop(PropID::HEADPHONES),
            Subject::Mode(Mode::BATTERY_LOW),
            Subject::Gesture(Gesture::perk_up()),
            Subject::Prop(PropID::CHARGING_BOLT),
        ])
        .lacking(vec![
            Subject::Mode(Mode::WATCHING_VIDEO),
            Subject::Prop(PropID::POPCORN_BUCKET),
            Subject::Mode(Mode::LISTENING),
            Subject::Prop(PropID::KEYBOARD_BACKLIGHT),
        ])
}
