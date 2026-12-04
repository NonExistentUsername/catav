//! The desktop's one entry point (Windows and Linux): everything platform-dependent about the cat
//! comes from one catalog, built for `Platform::Desktop` with what this computer can serve, so a
//! shell can't set up half a desktop cat:
//! - the brain's config takes the catalog's shortcut modifier (Ctrl, not ⌘);
//! - the settings read from storage carry the catalog's availability, so the shell's readers
//!   (`senses_wanted`) see an unavailable feature as off, as the brain does;
//! - the statistics read keys by the catalog's platform (AltGr text counts);
//! - the session, its previews and the renderer share the catalog (wording, preview chords).
//!
//! The Mac's shell is `catav-ffi`, which keeps the Mac catalog (`BehaviorCatalog::standard`).

use crate::driver::{CatDriver, Source};
use crate::prefs::AppPrefs;
use crate::stats::StatsTracker;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::module_settings_store::ModuleSettingsStore;
use catav_core::behavior::settings_storage::SettingsStorage;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::platform::{Availability, Platform};
use catav_core::session::CatSession;
use catav_draw::raster::Fonts;
use catav_draw::renderer::RenderOptions;
use std::sync::Arc;

/// The desktop app's cat: a catalog for `Platform::Desktop` and what it hands out.
#[derive(Clone)]
pub struct Desktop {
    catalog: Arc<BehaviorCatalog>,
}

impl Desktop {
    /// How the desktop draws: rasterized on screen, with text, the Zzz posed every frame (no
    /// Core Animation).
    pub const RENDER_OPTIONS: RenderOptions = RenderOptions {
        on_screen: true,
        text: true,
        core_animation: false,
    };

    /// The features whose senses the desktop doesn't read in phase 4: the keyboard backlight,
    /// video (popcorn) and music.
    pub fn unavailable() -> Availability {
        Availability::without([
            ModuleID::KEYBOARD_BACKLIGHT,
            ModuleID::POPCORN,
            ModuleID::MUSIC,
        ])
    }

    /// The desktop as it ships: everything but [`Desktop::unavailable`].
    pub fn new() -> Desktop {
        Desktop::with_availability(Desktop::unavailable())
    }

    /// The desktop serving `availability`.
    pub fn with_availability(availability: Availability) -> Desktop {
        Desktop {
            catalog: BehaviorCatalog::standard_on(Platform::Desktop, availability),
        }
    }

    pub fn catalog(&self) -> &Arc<BehaviorCatalog> {
        &self.catalog
    }

    pub fn platform(&self) -> Platform {
        self.catalog.platform()
    }

    /// The person's module settings in `storage` (`ModuleSettingsStore::load`), with what this
    /// computer can't serve reading as off.
    pub fn load_settings(&self, storage: &dyn SettingsStorage) -> ModuleSettings {
        let mut settings = ModuleSettingsStore::load(storage, self.catalog.modules());
        settings.set_availability(self.catalog.availability().clone());
        settings
    }

    /// The brain's config: `modules` (with the catalog's availability), the mirroring pause and
    /// the desktop's shortcut modifier, Ctrl.
    pub fn brain_config(&self, prefs: &AppPrefs, mut modules: ModuleSettings) -> BrainConfig {
        modules.set_availability(self.catalog.availability().clone());
        prefs.brain_config(modules, self.platform())
    }

    /// An empty statistics book reading keys as the desktop does (AltGr text counts).
    pub fn stats(&self) -> StatsTracker {
        let mut stats = StatsTracker::new();
        stats.set_platform(self.platform());
        stats
    }

    /// A statistics book from a stats file, reading keys as the desktop does; `None` as
    /// [`StatsTracker::from_json`].
    pub fn stats_from_json(&self, json: &str) -> Option<StatsTracker> {
        let mut stats = StatsTracker::from_json(json)?;
        stats.set_platform(self.platform());
        Some(stats)
    }

    /// A live cat on `layout`, seeded `seed` (pick a random one: `CatSession`'s default is a
    /// fixed 42), with the settings in `modules` and `prefs`' mirroring pause
    /// ([`Desktop::brain_config`]: always the desktop's shortcut modifier and availability).
    pub fn session(
        &self,
        prefs: &AppPrefs,
        modules: ModuleSettings,
        layout: PhysicalLayout,
        seed: u64,
    ) -> CatSession {
        CatSession::new(
            KeyboardGeometry::make(layout),
            self.brain_config(prefs, modules),
            Some(seed),
            self.catalog.clone(),
        )
    }

    /// The person's cat as the desktop shows it: a session ([`Desktop::session`]) with the
    /// settings in `modules` and `prefs`' theme and key pop-ups (off by default on the desktop),
    /// drawn with [`Desktop::RENDER_OPTIONS`] and `fonts`. Set its width before the first step.
    pub fn driver(
        &self,
        prefs: &AppPrefs,
        modules: ModuleSettings,
        layout: PhysicalLayout,
        seed: u64,
        fonts: Option<Arc<dyn Fonts + Send + Sync>>,
    ) -> CatDriver {
        let session = self.session(prefs, modules, layout, seed);
        let mut driver = CatDriver::new(
            Source::Live(session),
            prefs.theme,
            Desktop::RENDER_OPTIONS,
            fonts,
        );
        driver.set_show_popups(prefs.show_key_popups);
        driver
    }
}

impl Default for Desktop {
    fn default() -> Desktop {
        Desktop::new()
    }
}
