//! What the shell's sensors ask the core, with no cat (the contract's "Sensors"): which senses the
//! settings want read, whether a backlight reading is worth sending, and which kinds of apps play
//! sound. The shell's `SenseLoop` reads the hardware; the rules are the core's.

use crate::{json, owned_c_string, utf8};
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::modules::battery::battery_module::BatteryModule;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::music::music_fact::AudioActivity;
use catav_core::modules::music::music_module::MusicModule;
use catav_core::modules::popcorn::video_playing_changed::VideoSense;
use serde::Deserialize;
use serde_json::json;
use std::ffi::c_char;
use std::ptr;

/// Which senses `Settings` wants read: `{"backlight","video","battery","music"}`, each a bool
/// (`KeyboardBacklightModule::wants_readings`, `VideoSense::wanted`, and the Battery and Music
/// switches). Whether the cat is on screen, which video and music also need, is the shell's.
/// NULL on bad `Settings`; the caller frees it.
///
/// # Safety
///
/// `settings_json` is NULL or a NUL-terminated string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_senses_wanted(settings_json: *const c_char) -> *mut c_char {
    let catalog = BehaviorCatalog::standard();
    // SAFETY: the caller's contract.
    let Some(s) = unsafe { utf8(settings_json) }.and_then(|j| json::settings(j, &catalog)) else {
        return ptr::null_mut();
    };
    let wanted = json!({
        "backlight": KeyboardBacklightModule::wants_readings(&s),
        "video": VideoSense::wanted(&s),
        "battery": s.is_on(&BatteryModule),
        "music": s.is_on(&MusicModule),
    });
    owned_c_string(&wanted.to_string())
}

/// Whether a backlight reading is worth sending (`KeyboardBacklightModule::should_report`): it
/// appears, disappears or moves more than 1 %. `old_state` is what was sent last: 0 nothing yet,
/// 1 no reading, 2 `old`; `new_present` says whether `new` is a reading. False for another state
/// or a reading used that isn't finite.
#[unsafe(no_mangle)]
pub extern "C" fn catav_backlight_should_report(
    old_state: u8,
    old: f64,
    new_present: bool,
    new: f64,
) -> bool {
    let old = match old_state {
        0 => None,
        1 => Some(None),
        2 if old.is_finite() => Some(Some(old)),
        _ => return false,
    };
    if new_present && !new.is_finite() {
        return false;
    }
    KeyboardBacklightModule::should_report(old, new_present.then_some(new))
}

/// A process using audio: its bundle identifier, and whether it plays and records.
#[derive(Deserialize)]
struct Process {
    #[serde(rename = "bundleID")]
    bundle_id: String,
    output: bool,
    input: bool,
}

/// Which kinds of apps play sound (`AudioActivity::classify`), from the processes using audio,
/// `[{"bundleID","output","input"}…]`, leaving out `own` (Catav: the purr):
/// `{"musicApp","browser","microphone"}`. NULL on bad JSON or a NULL `own`; the caller frees it.
/// Only the bundle identifiers are read, and nothing is kept.
///
/// # Safety
///
/// `processes_json` and `own` are NULL or NUL-terminated strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn catav_audio_classify(
    processes_json: *const c_char,
    own: *const c_char,
) -> *mut c_char {
    // SAFETY: the caller's contract.
    let (Some(list), Some(own)) = (unsafe { utf8(processes_json) }, unsafe { utf8(own) }) else {
        return ptr::null_mut();
    };
    let Ok(processes) = serde_json::from_str::<Vec<Process>>(list) else {
        return ptr::null_mut();
    };
    let processes: Vec<(&str, bool, bool)> = processes
        .iter()
        .map(|p| (p.bundle_id.as_str(), p.output, p.input))
        .collect();
    let a = AudioActivity::classify(&processes, own);
    let activity = json!({
        "musicApp": a.music_app,
        "browser": a.browser,
        "microphone": a.microphone,
    });
    owned_c_string(&activity.to_string())
}
