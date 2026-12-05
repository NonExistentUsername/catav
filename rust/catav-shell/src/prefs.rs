//! The app's own preferences, beside the module settings (`Catav/App/AppSettings.swift`): its
//! `catav.*` keys and defaults, as JSON. Key pop-ups are off by default on Windows and Linux
//! (the spec's password-field ruling: detection there is best effort) and on on the Mac; the
//! desktop's cat is Large by default (the size its CPU target is set at), the Mac's Medium.

use crate::bounds::bounded;
use crate::shortcut::Shortcut;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::placement::CornerAnchor;
use catav_core::platform::Platform;
use catav_draw::theme::CatTheme;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

/// The cat's size (`CatSize`): its width in points, its height the canvas's proportion.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CatSize {
    Small,
    Medium,
    Large,
}

impl CatSize {
    pub const ALL: [CatSize; 3] = [CatSize::Small, CatSize::Medium, CatSize::Large];

    /// Its stored name: `small`, `medium`, `large`.
    pub fn raw_value(self) -> &'static str {
        match self {
            CatSize::Small => "small",
            CatSize::Medium => "medium",
            CatSize::Large => "large",
        }
    }

    /// Its name in menus.
    pub fn title(self) -> &'static str {
        match self {
            CatSize::Small => "Small",
            CatSize::Medium => "Medium",
            CatSize::Large => "Large",
        }
    }

    /// The width in points: 140, 180, 240.
    pub fn width(self) -> f64 {
        match self {
            CatSize::Small => 140.0,
            CatSize::Medium => 180.0,
            CatSize::Large => 240.0,
        }
    }

    /// The height in points: `round(width × 172 / 200)`, 120, 155, 206.
    pub fn height(self) -> f64 {
        (self.width() * 172.0 / 200.0).round()
    }
}

/// The non-module preferences, under AppSettings' keys. Missing keys, and values of the wrong
/// type, read as the key's default, each on its own ([`AppPrefs::from_json`]); `Deserialize`
/// takes the desktop's defaults.
#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub struct AppPrefs {
    #[serde(rename = "catav.size")]
    pub size: CatSize,
    /// The display the cat was last on.
    #[serde(rename = "catav.displayID", skip_serializing_if = "Option::is_none")]
    pub display_id: Option<u32>,
    /// Where on it.
    #[serde(rename = "catav.anchor", skip_serializing_if = "Option::is_none")]
    pub anchor: Option<CornerAnchor>,
    #[serde(rename = "catav.hideInFullScreen")]
    pub hide_in_full_screen: bool,
    #[serde(rename = "catav.hideFromCapture")]
    pub hide_from_capture: bool,
    #[serde(rename = "catav.showKeyPopups")]
    pub show_key_popups: bool,
    #[serde(rename = "catav.theme")]
    pub theme: CatTheme,
    #[serde(rename = "catav.mirroringPaused")]
    pub mirroring_paused: bool,
    #[serde(rename = "catav.catVisible")]
    pub cat_visible: bool,
    #[serde(rename = "catav.onboardingDone")]
    pub onboarding_done: bool,
    /// The person's keyboard is an ISO one (learned from a key only it has): the cat starts with
    /// that shape. Desktop only; the Mac reads the keyboard's own type.
    #[serde(rename = "catav.isoKeyboard")]
    pub iso_keyboard: bool,
    /// The chord that shows or hides the cat (`KeyboardShortcuts_toggleCat`); `None`: none. Always
    /// written, `null` when none, so a cleared shortcut stays cleared.
    #[serde(rename = "catav.hideShortcut")]
    pub hide_shortcut: Option<Shortcut>,
}

impl AppPrefs {
    /// The desktop's defaults: AppSettings' with key pop-ups off, at the Large size.
    pub const fn desktop() -> AppPrefs {
        AppPrefs {
            size: CatSize::Large,
            display_id: None,
            anchor: None,
            hide_in_full_screen: false,
            hide_from_capture: false,
            show_key_popups: false,
            theme: CatTheme::INK,
            mirroring_paused: false,
            cat_visible: true,
            onboarding_done: false,
            iso_keyboard: false,
            hide_shortcut: Some(Shortcut::DEFAULT),
        }
    }

    /// The Mac's defaults (AppSettings'): Medium, key pop-ups on.
    pub const fn mac() -> AppPrefs {
        AppPrefs {
            size: CatSize::Medium,
            show_key_popups: true,
            ..AppPrefs::desktop()
        }
    }

    /// The preferences in `json`, each key read on its own as AppSettings reads it: a missing
    /// key, or a value that isn't one, is its value in `defaults` (an unknown size, a theme that
    /// doesn't decode, a display id beyond `u32`, an anchor whose offset is beyond ±1e9,
    /// `bounds::bounded`: the file is the person's to edit). Text that isn't a JSON object is
    /// `defaults`.
    pub fn from_json(json: &str, defaults: AppPrefs) -> AppPrefs {
        match serde_json::from_str::<Map<String, Value>>(json) {
            Ok(map) => AppPrefs::from_map(&map, defaults),
            Err(_) => defaults,
        }
    }

    fn from_map(map: &Map<String, Value>, d: AppPrefs) -> AppPrefs {
        fn read<T: DeserializeOwned>(map: &Map<String, Value>, key: &str) -> Option<T> {
            T::deserialize(map.get(key)?).ok()
        }
        AppPrefs {
            size: read(map, "catav.size").unwrap_or(d.size),
            display_id: read::<u32>(map, "catav.displayID").or(d.display_id),
            anchor: read::<CornerAnchor>(map, "catav.anchor")
                .filter(|a| {
                    [a.offset.dx, a.offset.dy]
                        .into_iter()
                        .all(|n| bounded(n).is_some())
                })
                .or(d.anchor),
            hide_in_full_screen: read(map, "catav.hideInFullScreen")
                .unwrap_or(d.hide_in_full_screen),
            hide_from_capture: read(map, "catav.hideFromCapture").unwrap_or(d.hide_from_capture),
            show_key_popups: read(map, "catav.showKeyPopups").unwrap_or(d.show_key_popups),
            theme: read(map, "catav.theme").unwrap_or(d.theme),
            mirroring_paused: read(map, "catav.mirroringPaused").unwrap_or(d.mirroring_paused),
            cat_visible: read(map, "catav.catVisible").unwrap_or(d.cat_visible),
            onboarding_done: read(map, "catav.onboardingDone").unwrap_or(d.onboarding_done),
            iso_keyboard: read(map, "catav.isoKeyboard").unwrap_or(d.iso_keyboard),
            // Missing or unreadable: the default; `null`: none.
            hide_shortcut: match map.get("catav.hideShortcut") {
                Some(Value::Null) => None,
                Some(value) => Shortcut::deserialize(value).ok().or(d.hide_shortcut),
                None => d.hide_shortcut,
            },
        }
    }

    /// The preferences as JSON, keys sorted; an unset display or anchor is left out.
    pub fn to_json(&self) -> String {
        // Through a `Value`, whose objects keep their keys sorted.
        serde_json::to_value(self)
            .map(|v| v.to_string())
            .unwrap_or_else(|_| "{}".to_string())
    }

    /// The preferences written over `existing`, the file's text: every key this version knows is
    /// set (an unset display or anchor removed), and the keys it doesn't know are kept, so a
    /// newer version's settings survive a save here. Text that isn't a JSON object is an empty
    /// file.
    pub fn to_json_over(&self, existing: &str) -> String {
        let mut map = serde_json::from_str::<Map<String, Value>>(existing).unwrap_or_default();
        for key in ["catav.displayID", "catav.anchor"] {
            map.remove(key);
        }
        if let Ok(Value::Object(mine)) = serde_json::to_value(self) {
            map.extend(mine);
        }
        Value::Object(map).to_string()
    }

    /// The brain's config (`AppSettings.brainConfig`) on `platform`: the module settings, the
    /// mirroring pause and the platform's shortcut modifier.
    pub fn brain_config(&self, modules: ModuleSettings, platform: Platform) -> BrainConfig {
        BrainConfig {
            modules,
            mirroring_paused: self.mirroring_paused,
            ..BrainConfig::for_platform(platform)
        }
    }
}

impl Default for AppPrefs {
    /// The desktop's defaults.
    fn default() -> AppPrefs {
        AppPrefs::desktop()
    }
}

impl<'de> Deserialize<'de> for AppPrefs {
    /// A JSON object, each key read on its own over the desktop's defaults.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<AppPrefs, D::Error> {
        let map = Map::<String, Value>::deserialize(deserializer)?;
        Ok(AppPrefs::from_map(&map, AppPrefs::desktop()))
    }
}
