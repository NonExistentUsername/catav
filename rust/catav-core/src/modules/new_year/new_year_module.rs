//! `Modules/NewYear/NewYearModule.swift`.

use super::countdown::Countdown;
use super::fireworks::Fireworks;
use super::garland::Garland;
use super::glance_up_rule::GlanceUpRule;
use super::holiday_scarf::HolidayScarf;
use super::new_year_fact::NewYearProjection;
use super::sparkler::Sparkler;
use crate::behavior::activity::Activity;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::brain_facts::BrainFacts;
use crate::behavior::modes::mode_tree::ModeSpec;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingKind, SettingSpec};
use crate::behavior::senses::calendar_fact::CalendarDay;

impl ModuleID {
    pub const NEW_YEAR: ModuleID = ModuleID::new("newYear");
}

/// New Year in the cat's corner: garlands of lights around the keyboard, a knitted holiday scarf,
/// and on New Year's Eve fireworks, a countdown on the number row and a midnight finale.
#[derive(Clone, Copy, Debug)]
pub struct NewYearModule;

impl NewYearModule {
    /// 0 Around New Year (Dec 27 – Jan 7), 1 Holiday season (Dec 1 – Jan 15), 2 Always.
    pub const WHEN: SettingKey<f64> = SettingKey::new(ModuleID::NEW_YEAR, "when", 0.0);
    pub const GARLANDS: SettingKey<bool> = SettingKey::new(ModuleID::NEW_YEAR, "garlands", true);
    /// Index into `GarlandLights::SETS`.
    pub const COLORS: SettingKey<f64> = SettingKey::new(ModuleID::NEW_YEAR, "colors", 0.0);
    /// 0 Combination, then the seven modes of a classic light-string controller (`GarlandLights`).
    pub const LIGHT_MODE: SettingKey<f64> = SettingKey::new(ModuleID::NEW_YEAR, "lightMode", 0.0);
    pub const SCARF: SettingKey<bool> = SettingKey::new(ModuleID::NEW_YEAR, "scarf", true);
    pub const FIREWORKS: SettingKey<bool> = SettingKey::new(ModuleID::NEW_YEAR, "fireworks", true);

    /// Whether the scarf and garlands are up, by the person's choice: always, the holiday season,
    /// or Dec 27 – Jan 7.
    pub fn decorated(facts: &BrainFacts) -> bool {
        let day = facts.fact::<CalendarDay>();
        let when = facts.config.modules.get(Self::WHEN);
        if when == 2.0 {
            true
        } else if when == 1.0 {
            day.within((12, 1), (1, 15))
        } else {
            day.within((12, 27), (1, 7))
        }
    }
}

impl BehaviorModule for NewYearModule {
    fn id(&self) -> ModuleID {
        ModuleID::NEW_YEAR
    }

    fn title(&self) -> &'static str {
        "New Year"
    }

    fn summary(&self) -> &'static str {
        "Garlands, a holiday scarf and fireworks at midnight."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![
            SettingSpec::number(
                Self::WHEN,
                "When",
                SettingKind::Choice(vec![
                    ("Around New Year (Dec 27 – Jan 7)", 0.0),
                    ("Holiday season (Dec 1 – Jan 15)", 1.0),
                    ("Always", 2.0),
                ]),
            ),
            SettingSpec::toggle(Self::GARLANDS, "Garlands"),
            SettingSpec::number(
                Self::COLORS,
                "Garland colors",
                SettingKind::Choice(vec![
                    ("Classic multicolor", 0.0),
                    ("Warm white", 1.0),
                    ("Cool white", 2.0),
                    ("Red & green", 3.0),
                    ("Blue & silver", 4.0),
                    ("Gold", 5.0),
                ]),
            )
            .with_shown_when(Self::GARLANDS),
            SettingSpec::number(
                Self::LIGHT_MODE,
                "Light mode",
                SettingKind::Choice(vec![
                    ("Combination (cycles through all)", 0.0),
                    ("Steady", 1.0),
                    ("Twinkle", 2.0),
                    ("Slow fade", 3.0),
                    ("Chase", 4.0),
                    ("In waves", 5.0),
                    ("Alternating flash", 6.0),
                    ("Random sparkle", 7.0),
                ]),
            )
            .with_shown_when(Self::GARLANDS),
            SettingSpec::toggle(Self::SCARF, "Holiday scarf"),
            SettingSpec::toggle(Self::FIREWORKS, "Fireworks").with_footnote(
                "Fireworks from 6 pm on New Year's Eve, the countdown on the number row and the \
                 midnight finale; every evening with Always.",
            ),
        ]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::new_year_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_prop(Garland);
        catalog.add_prop(HolidayScarf);
        catalog.add_prop(Fireworks);
        catalog.add_projection(NewYearProjection::new());
        catalog.add_reaction(GlanceUpRule);
        catalog.add_mode(ModeSpec::new_years_eve());
        catalog.add_activity(Activity::hold_sparkler());
        catalog.add_prop(Countdown);
        catalog.add_prop(Sparkler);
    }
}
