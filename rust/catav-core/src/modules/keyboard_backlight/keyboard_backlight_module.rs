//! `Modules/Backlight/KeyboardBacklightModule.swift`.

use super::keyboard_backlight_changed::KeyboardBacklightProjection;
use super::keyboard_backlight_prop::KeyboardBacklightProp;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{ModuleSettings, SettingKey, SettingKind, SettingSpec};
use crate::math::{max, min};
use crate::platform::Platform;

impl ModuleID {
    pub const KEYBOARD_BACKLIGHT: ModuleID = ModuleID::new("keyboardBacklight");
}

/// The cat's keyboard backlit like a MacBook's: in sync with this Mac's keyboard backlight, off,
/// or at a brightness of the person's choosing.
#[derive(Clone, Copy, Debug)]
pub struct KeyboardBacklightModule;

impl KeyboardBacklightModule {
    /// 0 Sync with this Mac, 1 Off, 2 Custom.
    pub const MODE: SettingKey<f64> = SettingKey::new(ModuleID::KEYBOARD_BACKLIGHT, "mode", 0.0);
    /// The Custom brightness, 0.1 … 1.
    pub const BRIGHTNESS: SettingKey<f64> =
        SettingKey::new(ModuleID::KEYBOARD_BACKLIGHT, "brightness", 0.6);

    /// Whether the app should read the Mac's backlight: the feature is on and set to Sync.
    pub fn wants_readings(settings: &ModuleSettings) -> bool {
        settings.is_on_id(ModuleID::KEYBOARD_BACKLIGHT, true) && settings.get(Self::MODE) == 0.0
    }

    /// Whether a new reading is worth sending: appearing, disappearing, or a change of more than
    /// 1 %. `old` is the last reading sent (`None`: none yet).
    pub fn should_report(old: Option<Option<f64>>, new: Option<f64>) -> bool {
        let Some(last) = old else {
            return true;
        };
        match (last, new) {
            (None, None) => false,
            (Some(a), Some(b)) => (a - b).abs() > 0.01,
            _ => true,
        }
    }

    /// How a backlight level shows on the little keyboard: a gentle curve, so the Mac's lowest
    /// levels still read.
    pub fn shown(level: f64) -> f64 {
        min(max(level, 0.0), 1.0).powf(0.6)
    }
}

impl BehaviorModule for KeyboardBacklightModule {
    fn id(&self) -> ModuleID {
        ModuleID::KEYBOARD_BACKLIGHT
    }

    fn title(&self) -> &'static str {
        "Keyboard backlight"
    }

    fn summary(&self) -> &'static str {
        "The cat's keyboard glows like yours."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        self.settings_on(Platform::Mac)
    }

    fn settings_on(&self, platform: Platform) -> Vec<SettingSpec> {
        vec![
            SettingSpec::number(
                Self::MODE,
                "Backlight",
                SettingKind::Choice(vec![
                    (
                        platform.pick("Sync with this Mac", "Sync with this computer"),
                        0.0,
                    ),
                    ("Off", 1.0),
                    ("Custom", 2.0),
                ]),
            )
            .with_footnote(platform.pick(
                "Sync needs a Mac with a backlit keyboard. The glow shows on the Space Gray and \
                 Midnight keyboards; on Silver, as on a real silver keyboard, it hardly shows.",
                "Sync needs a computer with a backlit keyboard. The glow shows on the Space Gray \
                 and Midnight keyboards; on Silver, as on a real silver keyboard, it hardly shows.",
            )),
            SettingSpec::number(
                Self::BRIGHTNESS,
                "Brightness",
                SettingKind::Slider(0.1..=1.0),
            )
            .with_shown_when_equals(Self::MODE, 2.0),
        ]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        self.previews_on(Platform::Mac)
    }

    fn previews_on(&self, platform: Platform) -> Vec<BehaviorPreview> {
        super::keyboard_backlight_previews::previews(platform)
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(KeyboardBacklightProjection);
        catalog.add_prop(KeyboardBacklightProp);
    }
}
