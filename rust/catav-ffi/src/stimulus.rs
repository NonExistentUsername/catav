//! A stimulus by name (the contract's "Stimulus" shape): `{"type":"<name>", …fields}`, the core
//! struct's fields in camelCase. Only what the shell senses crosses here: keys, the pointer,
//! bedtime and pausing have their own calls, and the brain sends itself the rest.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::behavior::senses::stimulus::{
    ActivityReport, ActivityRequested, DragBegan, DragEnded, ModifiersReported, NapRequested,
    SecureInputChanged, Stimulus,
};
use catav_core::modules::battery::battery_fact::BatteryChanged;
use catav_core::modules::headphones::headphones_changed::HeadphonesChanged;
use catav_core::modules::keyboard_backlight::keyboard_backlight_changed::KeyboardBacklightChanged;
use catav_core::modules::music::music_fact::{AudioActivity, AudioActivityChanged};
use catav_core::modules::popcorn::video_playing_changed::VideoPlayingChanged;
use catav_core::modules::welcome_back::welcome_back_fact::MacSlept;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum StimulusJson {
    ActivityReport {
        since_any_input: f64,
        since_keyboard: f64,
    },
    LocalTime {
        month: i64,
        day: i64,
        seconds_into_day: f64,
        southern: bool,
        utc_offset: f64,
        #[serde(default)]
        zone_latitude: Option<f64>,
        #[serde(default)]
        zone_longitude: Option<f64>,
        daylight_saving: bool,
    },
    SecureInputChanged {
        on: bool,
    },
    ModifiersReported {
        modifiers: u8,
    },
    MacSlept {
        duration: f64,
    },
    NapRequested,
    DragBegan,
    DragEnded,
    HeadphonesChanged {
        on: bool,
    },
    KeyboardBacklightChanged {
        #[serde(default)]
        level: Option<f64>,
    },
    VideoPlayingChanged {
        on: bool,
    },
    BatteryChanged {
        #[serde(default)]
        level: Option<f64>,
        charging: bool,
    },
    AudioActivityChanged {
        music_app: bool,
        browser: bool,
        microphone: bool,
    },
    /// An activity of the catalog, by name.
    ActivityRequested {
        name: String,
    },
}

/// The stimulus `json` names, or `None`: malformed, an unknown name or activity, or a date
/// that isn't one.
pub(crate) fn parse(json: &str, catalog: &BehaviorCatalog) -> Option<Box<dyn Stimulus>> {
    Some(match serde_json::from_str(json).ok()? {
        StimulusJson::ActivityReport {
            since_any_input,
            since_keyboard,
        } => Box::new(ActivityReport {
            since_any_input,
            since_keyboard,
        }),
        StimulusJson::LocalTime {
            month,
            day,
            seconds_into_day,
            southern,
            utc_offset,
            zone_latitude,
            zone_longitude,
            daylight_saving,
        } => {
            if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
                return None;
            }
            Box::new(LocalTime {
                month,
                day,
                seconds_into_day,
                southern,
                utc_offset,
                zone_latitude,
                zone_longitude,
                daylight_saving,
            })
        }
        StimulusJson::SecureInputChanged { on } => Box::new(SecureInputChanged { on }),
        StimulusJson::ModifiersReported { modifiers } => Box::new(ModifiersReported {
            modifiers: crate::modifier_set(modifiers),
        }),
        StimulusJson::MacSlept { duration } => Box::new(MacSlept { duration }),
        StimulusJson::NapRequested => Box::new(NapRequested),
        StimulusJson::DragBegan => Box::new(DragBegan),
        StimulusJson::DragEnded => Box::new(DragEnded),
        StimulusJson::HeadphonesChanged { on } => Box::new(HeadphonesChanged { on }),
        StimulusJson::KeyboardBacklightChanged { level } => {
            Box::new(KeyboardBacklightChanged { level })
        }
        StimulusJson::VideoPlayingChanged { on } => Box::new(VideoPlayingChanged { on }),
        StimulusJson::BatteryChanged { level, charging } => {
            Box::new(BatteryChanged { level, charging })
        }
        StimulusJson::AudioActivityChanged {
            music_app,
            browser,
            microphone,
        } => Box::new(AudioActivityChanged {
            activity: AudioActivity {
                music_app,
                browser,
                microphone,
            },
        }),
        StimulusJson::ActivityRequested { name } => {
            let activity = catalog.activities().iter().find(|a| a.name == name)?;
            Box::new(ActivityRequested {
                activity: activity.clone(),
            })
        }
    })
}
