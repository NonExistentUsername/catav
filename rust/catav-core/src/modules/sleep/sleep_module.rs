//! `Modules/Sleep/SleepModule.swift`.

use crate::animation::clips::ClipSpec;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::mode_tree::ModeSpec;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{ModuleSettings, SettingKey, SettingKind, SettingSpec};

impl ModuleID {
    pub const SLEEP: ModuleID = ModuleID::new("sleep");
}

/// Dozing off: drowsy when the person is away, asleep after a while (or on Nap Now), and the
/// startle or gentle wake.
#[derive(Clone, Copy, Debug)]
pub struct SleepModule;

impl SleepModule {
    /// Seconds without input before the cat falls asleep (halved at bedtime; drowsy at half that,
    /// at most a minute).
    pub const FALL_ASLEEP_AFTER: SettingKey<f64> =
        SettingKey::new(ModuleID::SLEEP, "fallAsleepAfter", 120.0);
    pub const BEDTIME: SettingKey<bool> = SettingKey::new(ModuleID::SLEEP, "bedtime", true);
    /// Minutes from midnight.
    pub const BEDTIME_START: SettingKey<f64> =
        SettingKey::new(ModuleID::SLEEP, "bedtimeStart", 23.0 * 60.0);
    pub const BEDTIME_END: SettingKey<f64> =
        SettingKey::new(ModuleID::SLEEP, "bedtimeEnd", 6.0 * 60.0);

    /// Whether it's bedtime at this minute of the day: Sleep on, Bedtime on, and inside From–To
    /// (which wraps past midnight when From is later than To).
    pub fn is_bedtime(settings: &ModuleSettings, minute_of_day: i64) -> bool {
        if !settings.is_on_id(ModuleID::SLEEP, true) || !settings.get(Self::BEDTIME) {
            return false;
        }
        let m = minute_of_day;
        let start = settings.get(Self::BEDTIME_START) as i64;
        let end = settings.get(Self::BEDTIME_END) as i64;
        if start <= end {
            m >= start && m < end
        } else {
            m >= start || m < end
        }
    }
}

impl BehaviorModule for SleepModule {
    fn id(&self) -> ModuleID {
        ModuleID::SLEEP
    }

    fn title(&self) -> &'static str {
        "Sleep"
    }

    fn summary(&self) -> &'static str {
        "Naps when you're away; sleepier at bedtime."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![
            SettingSpec::number(
                Self::FALL_ASLEEP_AFTER,
                "Fall asleep after",
                SettingKind::Choice(vec![
                    ("30 seconds", 30.0),
                    ("1 minute", 60.0),
                    ("2 minutes", 120.0),
                    ("3 minutes", 180.0),
                    ("5 minutes", 300.0),
                    ("10 minutes", 600.0),
                    ("15 minutes", 900.0),
                ]),
            ),
            SettingSpec::toggle(Self::BEDTIME, "Bedtime"),
            SettingSpec::number(Self::BEDTIME_START, "From", SettingKind::TimeOfDay)
                .with_shown_when(Self::BEDTIME),
            SettingSpec::number(Self::BEDTIME_END, "To", SettingKind::TimeOfDay)
                .with_shown_when(Self::BEDTIME),
        ]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::sleep_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_mode(ModeSpec::asleep());
        catalog.add_mode(ModeSpec::drowsy());
        catalog.add_clip(ClipSpec::settle_to_sleep());
    }
}
