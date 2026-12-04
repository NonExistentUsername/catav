//! The desktop's one entry point (`catav_shell::app::Desktop`): its catalog sets up the whole
//! cat, so none of the desktop's three switches (the shortcut modifier, the settings'
//! availability, the statistics' platform) can be missed.

use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::settings_storage::{MemoryStorage, SettingsStorage};
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::platform::{Availability, Platform};
use catav_core::session::CatSession;
use catav_core::stats::LocalDay;
use catav_shell::app::Desktop;
use catav_shell::prefs::AppPrefs;
use catav_shell::preview::PreviewDriver;
use catav_shell::senses::senses_wanted;
use catav_shell::stats::StatsTracker;

const DAY: LocalDay = LocalDay {
    year: 2026,
    month: 12,
    day: 4,
};

fn chord(kind: KeyEventKind, code: KeyCode, chars: &str, modifiers: ModifierSet) -> KeyEvent {
    KeyEvent {
        characters: chars.to_string(),
        modifiers,
        ..KeyEvent::new(kind, code, 0.0)
    }
}

/// How many times the cat makes `gesture` after `code` is pressed with `modifiers`.
fn gestures_after(
    mut session: CatSession,
    code: KeyCode,
    modifiers: ModifierSet,
    g: &Gesture,
) -> usize {
    let mut count = 0;
    for frame in 1..=150 {
        let t = f64::from(frame) / 30.0;
        if frame == 30 || frame == 33 {
            let kind = if frame == 30 {
                KeyEventKind::Down
            } else {
                KeyEventKind::Up
            };
            let mut e = chord(kind, code, "", modifiers);
            e.time = t;
            session.handle(e);
        }
        count += session
            .step_to(t)
            .output
            .gestures
            .iter()
            .filter(|x| *x == g)
            .count();
    }
    count
}

#[test]
fn the_desktop_is_wired_from_its_catalog() {
    let desktop = Desktop::new();
    assert_eq!(desktop.platform(), Platform::Desktop);
    let prefs = AppPrefs::desktop();
    let mut storage = MemoryStorage::new();
    for module in ["music", "popcorn", "keyboardBacklight", "battery"] {
        storage.set_bool(&format!("catav.{module}.on"), true);
    }
    let settings = desktop.load_settings(&storage);

    // Ctrl+C picks up the chip; Win+C (the core's ⌘) does nothing.
    let config = desktop.brain_config(&prefs, settings.clone());
    assert_eq!(config.shortcut_modifier, ModifierSet::CONTROL);
    let session = || desktop.session(&prefs, settings.clone(), PhysicalLayout::PcAnsi, 7);
    let pick_up = Gesture::pick_up_chip();
    assert_eq!(
        gestures_after(session(), KeyCode::C, ModifierSet::CONTROL, &pick_up),
        1
    );
    assert_eq!(
        gestures_after(session(), KeyCode::C, ModifierSet::COMMAND, &pick_up),
        0
    );

    // The driver the app runs is the same cat: Ctrl shortcuts, the desktop's catalog, pop-ups
    // off (the desktop's default).
    let driver = desktop.driver(&prefs, settings.clone(), PhysicalLayout::PcAnsi, 7, None);
    let live = driver.live().unwrap();
    assert_eq!(
        live.cat().brain.config().shortcut_modifier,
        ModifierSet::CONTROL
    );
    assert_eq!(live.cat().brain.catalog().platform(), Platform::Desktop);
    assert!(!live.show_popups);
    assert_eq!(driver.options(), Desktop::RENDER_OPTIONS);

    // AltGr text (Windows' Ctrl+Alt with a character) counts in the statistics and the speed.
    let typed = |mut stats: StatsTracker| {
        let mut at = 0.0;
        for _ in 0..20 {
            let mut e = chord(
                KeyEventKind::Down,
                KeyCode::Q,
                "@",
                ModifierSet::CONTROL | ModifierSet::OPTION,
            );
            e.time = at;
            stats.record_key(&e, DAY, at);
            at += 0.2;
        }
        assert_eq!(stats.report(DAY).unwrap().today.keys, 20);
        stats.wpm(at)
    };
    assert!(typed(desktop.stats()).is_some());
    assert!(
        typed(
            desktop
                .stats_from_json(&StatsTracker::new().to_json())
                .unwrap()
        )
        .is_some()
    );
    assert_eq!(
        typed(StatsTracker::new()),
        None,
        "the Mac's rule, for contrast"
    );

    // A feature this computer can't serve reads as off, to the shell's senses and to the brain,
    // though the person switched it on; one it can serve reads as switched.
    let wanted = senses_wanted(&settings);
    assert!(!wanted.music && !wanted.video && !wanted.backlight);
    assert!(wanted.battery);
    let modules = &live.cat().brain.config().modules;
    assert!(!modules.is_on_id(ModuleID::MUSIC, false));
    assert!(modules.is_on_id(ModuleID::BATTERY, false));
    // The same storage, everything served: all on.
    let everything = Desktop::with_availability(Availability::all());
    let wanted = senses_wanted(&everything.load_settings(&storage));
    assert!(wanted.music && wanted.video && wanted.backlight && wanted.battery);
    // Settings handed over without availability get the catalog's in the brain's config.
    let bare = everything.load_settings(&storage);
    let config = desktop.brain_config(&prefs, bare);
    assert!(!config.modules.is_on_id(ModuleID::MUSIC, false));

    // An unavailable feature has no preview to play; an available one does.
    let geometry = || KeyboardGeometry::make(PhysicalLayout::PcAnsi);
    let music = desktop
        .catalog()
        .modules()
        .iter()
        .find(|m| m.id() == ModuleID::MUSIC)
        .unwrap();
    let scene = music.previews_on(Platform::Desktop)[0].id;
    assert!(
        PreviewDriver::new(
            "music",
            scene,
            settings.clone(),
            geometry(),
            desktop.catalog().clone()
        )
        .is_none()
    );
    assert!(
        PreviewDriver::new(
            "music",
            scene,
            settings.clone(),
            geometry(),
            everything.catalog().clone()
        )
        .is_some()
    );
}
