//! The core on Windows and Linux (phase 4a): the PC keyboards, Copy, Paste and Save on Ctrl,
//! the desktop's wording, features its senses can't serve, and AltGr text. The Mac's own
//! behavior is the rest of the suite's (and the golden traces').

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::behavior_preview::BehaviorPreview;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::module::{BehaviorModule, ModuleID};
use catav_core::behavior::module_settings::{ModuleSettings, SettingKind, SettingSpec};
use catav_core::behavior::preview_player::PreviewPlayer;
use catav_core::behavior::props::PropID;
use catav_core::behavior::senses::stimulus::KeyInput;
use catav_core::geom::Rect;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::{KeyCode, KeyRole, ModifierKind, Side};
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::keyboard::us_key_labels::USKeyLabels;
use catav_core::math::{max, min};
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::music::music_module::MusicModule;
use catav_core::modules::popcorn::popcorn_module::PopcornModule;
use catav_core::modules::popcorn::video_playing_changed::VideoSense;
use catav_core::modules::reactions::reactions_module::ReactionsModule;
use catav_core::platform::{Availability, Platform};
use catav_core::session::CatSession;
use std::collections::HashSet;
use std::sync::Arc;
use support::test_cat::TestCat;

const PC: [PhysicalLayout; 2] = [PhysicalLayout::PcAnsi, PhysicalLayout::PcIso];
const MAC: [PhysicalLayout; 3] = [
    PhysicalLayout::Ansi,
    PhysicalLayout::Iso,
    PhysicalLayout::Jis,
];

/// What the desktop can't sense in phase 4: the keyboard backlight, a video playing, music.
fn phase4_unavailable() -> Availability {
    Availability::without([
        ModuleID::KEYBOARD_BACKLIGHT,
        ModuleID::POPCORN,
        ModuleID::MUSIC,
    ])
}

fn desktop_catalog() -> Arc<BehaviorCatalog> {
    BehaviorCatalog::standard_on(Platform::Desktop, phase4_unavailable())
}

// MARK: - The PC keyboards

/// Each row's width; a tall key counts in every row it spans, the stacked arrows as one column.
fn row_widths(g: &KeyboardGeometry) -> Vec<f64> {
    let mut rows = [0.0; 5];
    for key in &g.keys {
        if key.rect.height() < 0.9 {
            continue;
        }
        let row = ((key.rect.min_y() - KeyboardGeometry::ROW_ORIGIN) / KeyboardGeometry::ROW_PITCH)
            .round() as usize;
        let spans = (key.rect.height() / KeyboardGeometry::ROW_PITCH).round() as usize;
        for width in &mut rows[row..row + spans] {
            *width += key.rect.width();
        }
    }
    rows[4] += 1.0;
    rows.to_vec()
}

fn overlap(a: Rect, b: Rect) -> f64 {
    let w = min(a.max_x(), b.max_x()) - max(a.min_x(), b.min_x());
    let h = min(a.max_y(), b.max_y()) - max(a.min_y(), b.min_y());
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

/// The bottom row left of the arrows: (code, width, role, symbol).
fn bottom_row(g: &KeyboardGeometry) -> Vec<(KeyCode, f64, KeyRole, Option<&'static str>)> {
    let y = KeyboardGeometry::ROW_ORIGIN + 4.0 * KeyboardGeometry::ROW_PITCH;
    let mut keys: Vec<_> = g
        .keys
        .iter()
        .filter(|k| (k.rect.min_y() - y).abs() < 1e-9 && k.rect.max_x() <= 11.5 + 1e-9)
        .collect();
    keys.sort_by(|a, b| a.rect.min_x().total_cmp(&b.rect.min_x()));
    keys.iter()
        .map(|k| (k.code, k.rect.width(), k.role, k.symbol))
        .collect()
}

#[test]
fn pc_layouts_draw_every_cap() {
    for layout in PC {
        let g = KeyboardGeometry::make(layout);
        assert_eq!(g.layout, layout);
        assert!(layout.is_pc());
        // One key fewer than the Mac's: no fn, and Ctrl on both sides instead of ⌘ on both.
        let mac = KeyboardGeometry::make(if layout == PhysicalLayout::PcAnsi {
            PhysicalLayout::Ansi
        } else {
            PhysicalLayout::Iso
        });
        assert_eq!(g.keys.len(), mac.keys.len() - 1, "{layout:?}");
        assert_eq!(
            g.keys.len(),
            if layout == PhysicalLayout::PcAnsi {
                63
            } else {
                64
            }
        );

        for w in row_widths(&g) {
            assert!(
                (w - KeyboardGeometry::WIDTH).abs() < 1e-9,
                "{layout:?}: {w}"
            );
        }
        let bounds = Rect::new(
            0.0,
            KeyboardGeometry::ROW_ORIGIN,
            KeyboardGeometry::WIDTH,
            5.0 * KeyboardGeometry::ROW_PITCH,
        );
        for (i, a) in g.keys.iter().enumerate() {
            assert!(
                a.rect.min_x() >= -1e-9
                    && a.rect.max_x() <= bounds.max_x() + 1e-9
                    && a.rect.min_y() >= bounds.min_y() - 1e-9
                    && a.rect.max_y() <= bounds.max_y() + 1e-9,
                "{layout:?} {:?} outside the keyboard",
                a.code
            );
            for b in &g.keys[i + 1..] {
                assert!(
                    overlap(a.rect, b.rect) < 1e-9,
                    "{layout:?}: {:?} overlaps {:?}",
                    a.code,
                    b.code
                );
            }
        }

        // Every cap has something to show: its word, or a character key's US label.
        let codes: HashSet<KeyCode> = g.keys.iter().map(|k| k.code).collect();
        assert_eq!(codes.len(), g.keys.len());
        for key in &g.keys {
            assert_eq!(g.cap(key.code), Some(*key));
            match key.role {
                KeyRole::Character => assert!(
                    USKeyLabels::labels().contains_key(&key.code),
                    "{layout:?} {:?} has no label",
                    key.code
                ),
                KeyRole::Space => assert_eq!(key.symbol, None),
                _ => assert!(key.symbol.is_some(), "{layout:?} {:?}", key.code),
            }
        }

        // Words, not the Mac's glyphs; the arrows stay arrows.
        let words = [
            "Ctrl", "Win", "Alt", "AltGr", "Shift", "Tab", "Caps", "Enter", "Bksp",
        ];
        let arrows = ["←", "↑", "↓", "→"];
        for key in &g.keys {
            if let Some(s) = key.symbol {
                assert!(
                    words.contains(&s) || arrows.contains(&s),
                    "{layout:?} {:?}: {s}",
                    key.code
                );
            }
        }
        let symbol = |code| g.cap(code).and_then(|k| k.symbol);
        assert_eq!(symbol(KeyCode::DELETE), Some("Bksp"));
        assert_eq!(symbol(KeyCode::TAB), Some("Tab"));
        assert_eq!(symbol(KeyCode::CAPS_LOCK), Some("Caps"));
        assert_eq!(symbol(KeyCode::RETURN), Some("Enter"));
        assert_eq!(symbol(KeyCode::LEFT_SHIFT), Some("Shift"));
        assert_eq!(symbol(KeyCode::RIGHT_SHIFT), Some("Shift"));

        // Ctrl, Win, Alt, space, Alt (AltGr on ISO), Ctrl; the arrows as on the Mac.
        let right_alt = if layout == PhysicalLayout::PcIso {
            "AltGr"
        } else {
            "Alt"
        };
        let modifier = |k, s| KeyRole::Modifier(k, s);
        assert_eq!(
            bottom_row(&g),
            vec![
                (
                    KeyCode::CONTROL,
                    1.25,
                    modifier(ModifierKind::Control, Side::Left),
                    Some("Ctrl")
                ),
                (
                    KeyCode::COMMAND,
                    1.25,
                    modifier(ModifierKind::Command, Side::Left),
                    Some("Win")
                ),
                (
                    KeyCode::OPTION,
                    1.25,
                    modifier(ModifierKind::Option, Side::Left),
                    Some("Alt")
                ),
                (KeyCode::SPACE, 5.25, KeyRole::Space, None),
                (
                    KeyCode::RIGHT_OPTION,
                    1.25,
                    modifier(ModifierKind::Option, Side::Right),
                    Some(right_alt)
                ),
                (
                    KeyCode::RIGHT_CONTROL,
                    1.25,
                    modifier(ModifierKind::Control, Side::Right),
                    Some("Ctrl")
                ),
            ]
        );
        for code in [
            KeyCode::LEFT_ARROW,
            KeyCode::UP_ARROW,
            KeyCode::DOWN_ARROW,
            KeyCode::RIGHT_ARROW,
        ] {
            assert_eq!(g.cap(code), mac.cap(code), "{layout:?} {code:?}");
        }

        // No fn key (a PC's hooks can't see it): it lands on Ctrl, as on a MacBook. The right Win
        // key isn't drawn: it lands on the left one.
        assert!(!codes.contains(&KeyCode::FUNCTION));
        assert_eq!(
            g.cap(KeyCode::FUNCTION).map(|k| k.code),
            Some(KeyCode::CONTROL)
        );
        assert!(!codes.contains(&KeyCode::RIGHT_COMMAND));
        assert_eq!(
            g.cap(KeyCode::RIGHT_COMMAND).map(|k| k.code),
            Some(KeyCode::COMMAND)
        );
        // JIS stays the Mac's.
        for jis in [
            KeyCode::JIS_YEN,
            KeyCode::JIS_UNDERSCORE,
            KeyCode::JIS_EISU,
            KeyCode::JIS_KANA,
        ] {
            assert!(!codes.contains(&jis));
        }
    }

    // ISO's two extra keys sit where they do on the Mac's ISO keyboard.
    let iso = KeyboardGeometry::make(PhysicalLayout::PcIso);
    let mac_iso = KeyboardGeometry::make(PhysicalLayout::Iso);
    for code in [KeyCode::ISO_SECTION, KeyCode::GRAVE, KeyCode::RETURN] {
        assert_eq!(
            iso.cap(code).map(|k| k.rect),
            mac_iso.cap(code).map(|k| k.rect)
        );
    }

    // The Mac's keyboards are the Mac's: glyphs and fn, and no PC layout among them.
    for layout in MAC {
        assert!(!layout.is_pc());
        let g = KeyboardGeometry::make(layout);
        assert_eq!(g.cap(KeyCode::DELETE).and_then(|k| k.symbol), Some("⌫"));
        assert_eq!(g.cap(KeyCode::FUNCTION).and_then(|k| k.symbol), Some("fn"));
        assert_eq!(
            g.cap(KeyCode::RIGHT_COMMAND).map(|k| k.code),
            Some(KeyCode::RIGHT_COMMAND)
        );
    }
}

// MARK: - Copy, Paste and Save on Ctrl

fn key(code: KeyCode, modifiers: ModifierSet, types_text: bool) -> [KeyInput; 2] {
    let down = KeyInput {
        kind: KeyEventKind::Down,
        code,
        is_repeat: false,
        modifiers,
        types_text,
    };
    [
        down,
        KeyInput {
            kind: KeyEventKind::Up,
            ..down
        },
    ]
}

/// How often the cat played `g` after `chords` (each a chord with these modifiers, 4 s apart),
/// with `config`.
fn reactions(config: BrainConfig, chords: &[(KeyCode, ModifierSet, bool)], g: &Gesture) -> usize {
    let mut cat = TestCat::with(BehaviorCatalog::standard(), config, 20.0, false);
    for (i, &(code, modifiers, types_text)) in chords.iter().enumerate() {
        let t = 1.0 + 4.0 * i as f64;
        let [down, up] = key(code, modifiers, types_text);
        cat.send(down, t);
        cat.send(up, t + 0.08);
    }
    cat.run(1.0 + 4.0 * chords.len() as f64);
    cat.gestures().iter().filter(|x| *x == g).count()
}

fn on(platform: Platform) -> BrainConfig {
    let mut c = BrainConfig::for_platform(platform);
    c.set_sleep_delay(900.0);
    c
}

#[test]
fn ctrl_shortcuts_on_desktop() {
    let ctrl = ModifierSet::CONTROL;
    let cmd = ModifierSet::COMMAND;
    assert_eq!(BrainConfig::new().shortcut_modifier, cmd);
    assert_eq!(BrainConfig::default().shortcut_modifier, cmd);
    assert_eq!(BrainConfig::for_platform(Platform::Mac), BrainConfig::new());
    assert_eq!(
        BrainConfig::for_platform(Platform::Desktop).shortcut_modifier,
        ctrl
    );
    assert_eq!(Platform::default(), Platform::Mac);

    // Ctrl+C picks up the chip, Ctrl+V pats it down, Ctrl+S stamps; ⌘ does nothing there.
    let desktop = || on(Platform::Desktop);
    let pick_up = Gesture::pick_up_chip();
    assert_eq!(
        reactions(desktop(), &[(KeyCode::C, ctrl, false)], &pick_up),
        1
    );
    assert_eq!(
        reactions(desktop(), &[(KeyCode::X, ctrl, false)], &pick_up),
        1
    );
    assert_eq!(
        reactions(
            desktop(),
            &[(KeyCode::C, ctrl, false), (KeyCode::V, ctrl, false)],
            &Gesture::pat_chip()
        ),
        1
    );
    assert_eq!(
        reactions(
            desktop(),
            &[(KeyCode::S, ctrl, false)],
            &Gesture::save_stamp()
        ),
        1
    );
    assert_eq!(
        reactions(desktop(), &[(KeyCode::C, cmd, false)], &pick_up),
        0
    );
    // AltGr+C typing "ć" (Polish) arrives as Ctrl+Alt+C with text: typing, not a copy.
    assert_eq!(
        reactions(
            desktop(),
            &[(KeyCode::C, ctrl | ModifierSet::OPTION, true)],
            &pick_up
        ),
        0
    );

    // The Mac unchanged: ⌘C and ⌘S react, Ctrl+C doesn't.
    let mac = || on(Platform::Mac);
    assert_eq!(reactions(mac(), &[(KeyCode::C, cmd, false)], &pick_up), 1);
    assert_eq!(
        reactions(mac(), &[(KeyCode::S, cmd, false)], &Gesture::save_stamp()),
        1
    );
    assert_eq!(reactions(mac(), &[(KeyCode::C, ctrl, false)], &pick_up), 0);

    // The previews say so, and play on the desktop's catalog with its config.
    let when = |platform, id| {
        ReactionsModule
            .previews_on(platform)
            .into_iter()
            .find(|p| p.id == id)
            .map(|p| p.when)
    };
    assert_eq!(
        when(Platform::Mac, "copyPaste"),
        Some("When you press ⌘C, then ⌘V.")
    );
    assert_eq!(when(Platform::Mac, "save"), Some("When you press ⌘S."));
    assert_eq!(
        when(Platform::Desktop, "copyPaste"),
        Some("When you press Ctrl+C, then Ctrl+V.")
    );
    assert_eq!(
        when(Platform::Desktop, "save"),
        Some("When you press Ctrl+S.")
    );
    let catalog = desktop_catalog();
    for preview in ReactionsModule.previews_on(Platform::Desktop) {
        let mut player = PreviewPlayer::new(
            preview.clone(),
            ModuleID::REACTIONS,
            ModuleSettings::new(),
            KeyboardGeometry::make(PhysicalLayout::PcAnsi),
            catalog.clone(),
        );
        assert_eq!(
            player.cat().brain.config().shortcut_modifier,
            ModifierSet::CONTROL
        );
        player.skip();
        player.advance(preview.length, 60.0);
        assert!(player.is_done(), "reactions.{} on the desktop", preview.id);
    }
}

// MARK: - The desktop's words

/// Every text Settings shows for `m` on `platform`: title, summary, options and previews.
fn texts(m: &dyn BehaviorModule, platform: Platform) -> Vec<&'static str> {
    let mut out = vec![m.title(), m.summary()];
    for spec in m.settings_on(platform) {
        out.push(spec.title);
        out.extend(spec.footnote);
        if let SettingKind::Choice(choices) = &spec.kind {
            out.extend(choices.iter().map(|(t, _)| *t));
        }
    }
    for p in m.previews_on(platform) {
        out.push(p.title);
        out.push(p.when);
    }
    out
}

fn scenes(v: &[BehaviorPreview]) -> Vec<(&'static str, &'static str, &'static str)> {
    v.iter().map(|p| (p.id, p.title, p.when)).collect()
}

fn storage_keys(v: &[SettingSpec]) -> Vec<String> {
    v.iter().map(|s| s.storage_key.clone()).collect()
}

#[test]
fn desktop_words_name_this_computer() {
    let catalog = desktop_catalog();
    assert_eq!(catalog.platform(), Platform::Desktop);
    assert_eq!(BehaviorCatalog::standard().platform(), Platform::Mac);
    for m in catalog.modules() {
        // The Mac's words stay the Mac's, option for option and scene for scene.
        assert_eq!(m.settings_on(Platform::Mac), m.settings(), "{}", m.id());
        assert_eq!(
            scenes(&m.previews_on(Platform::Mac)),
            scenes(&m.previews()),
            "{}",
            m.id()
        );
        // The desktop's are the same options and scenes, never naming a Mac, ⌘ or Return; Petting
        // has no purr options until the desktop has a sound.
        let options = if m.id() == ModuleID::PETTING {
            vec![]
        } else {
            storage_keys(&m.settings())
        };
        assert_eq!(
            storage_keys(&m.settings_on(Platform::Desktop)),
            options,
            "{}",
            m.id()
        );
        let ids = |v: &[BehaviorPreview]| v.iter().map(|p| p.id).collect::<Vec<_>>();
        assert_eq!(
            ids(&m.previews_on(Platform::Desktop)),
            ids(&m.previews()),
            "{}",
            m.id()
        );
        for text in texts(m.as_ref(), Platform::Desktop) {
            assert!(
                !text.contains("Mac") && !text.contains('⌘') && !text.contains("Return"),
                "{}: {text:?}",
                m.id()
            );
        }
    }
    let footnote = |m: &dyn BehaviorModule, platform| {
        m.settings_on(platform)
            .iter()
            .find_map(|s| s.footnote)
            .unwrap_or_default()
    };
    let night = catalog
        .modules()
        .iter()
        .find(|m| m.id() == ModuleID::NIGHT_EYES)
        .unwrap();
    assert!(
        footnote(night.as_ref(), Platform::Mac).starts_with("Your location stays on this Mac.")
    );
    assert!(
        footnote(night.as_ref(), Platform::Desktop)
            .starts_with("Your location stays on this computer.")
    );
    let choices = |platform| match &KeyboardBacklightModule.settings_on(platform)[0].kind {
        SettingKind::Choice(c) => c[0].0,
        _ => "",
    };
    assert_eq!(choices(Platform::Mac), "Sync with this Mac");
    assert_eq!(choices(Platform::Desktop), "Sync with this computer");
}

// MARK: - Features the desktop can't serve

#[test]
fn unavailable_modules_read_off() {
    let unavailable = phase4_unavailable();
    assert!(Availability::all().is_available(ModuleID::MUSIC));
    assert!(!unavailable.is_available(ModuleID::MUSIC));
    assert!(unavailable.is_available(ModuleID::SLEEP));
    assert_eq!(
        unavailable.unavailable().collect::<Vec<_>>(),
        vec![
            ModuleID::KEYBOARD_BACKLIGHT,
            ModuleID::MUSIC,
            ModuleID::POPCORN
        ]
    );

    // Read off whatever the switch says; the person's choice is kept for when it can be served.
    let mut s = ModuleSettings::new();
    s.set_on(ModuleID::MUSIC, true);
    s.set(KeyboardBacklightModule::MODE, 2.0);
    assert!(s.is_on(&MusicModule) && s.is_on(&PopcornModule));
    let entries = s.entries();
    s.set_availability(unavailable.clone());
    assert_eq!(s.availability(), &unavailable);
    assert!(!s.is_on(&MusicModule));
    assert!(!s.is_on(&PopcornModule));
    assert!(!s.is_on(&KeyboardBacklightModule));
    assert!(!s.is_on_id(ModuleID::KEYBOARD_BACKLIGHT, true));
    assert!(s.is_on(&ReactionsModule));
    assert!(s.is_on_id(ModuleID::SLEEP, true));
    assert!(!VideoSense::wanted(&s));
    s.set(KeyboardBacklightModule::MODE, 0.0);
    assert!(!KeyboardBacklightModule::wants_readings(&s));
    assert_eq!(s.entries().len(), entries.len());

    // The catalog says which; the Mac's has everything.
    let catalog = desktop_catalog();
    assert_eq!(catalog.availability(), &unavailable);
    assert_eq!(
        BehaviorCatalog::standard().availability(),
        &Availability::all()
    );
    assert!(
        BehaviorCatalog::standard_on(Platform::Mac, Availability::all())
            .availability()
            .is_available(ModuleID::KEYBOARD_BACKLIGHT)
    );

    // The brain takes the catalog's: a Custom backlight shows on the Mac, not on the desktop,
    // whatever config the shell hands it.
    let backlight = |catalog: Arc<BehaviorCatalog>| {
        let mut c = BrainConfig::new();
        c.modules.set(KeyboardBacklightModule::MODE, 2.0);
        let mut cat = TestCat::with(catalog, c, 20.0, false);
        cat.run(1.0);
        let last = cat.frames().last().unwrap();
        last.output
            .props
            .iter()
            .any(|p| p.id == PropID::KEYBOARD_BACKLIGHT)
    };
    assert!(backlight(BehaviorCatalog::standard()));
    assert!(!backlight(catalog.clone()));
    let mut session = CatSession::new(
        KeyboardGeometry::make(PhysicalLayout::PcAnsi),
        BrainConfig::for_platform(Platform::Desktop),
        None,
        catalog,
    );
    assert!(!session.cat().brain.config().modules.is_on(&MusicModule));
    let mut c = BrainConfig::for_platform(Platform::Desktop);
    c.modules.set_on(ModuleID::MUSIC, true);
    session.cat_mut().brain.set_config(c);
    assert!(!session.cat().brain.config().modules.is_on(&MusicModule));
}

// MARK: - AltGr

fn typed(code: KeyCode, text: &str, modifiers: ModifierSet) -> KeyEvent {
    let mut e = KeyEvent::new(KeyEventKind::Down, code, 0.0);
    e.characters = text.to_string();
    e.modifiers = modifiers;
    e
}

#[test]
fn altgr_text_counts_as_typing() {
    let altgr = ModifierSet::CONTROL | ModifierSet::OPTION;
    let desktop = Platform::Desktop;
    // Windows reports AltGr as Ctrl+Alt: Polish ą, German @, Ukrainian ґ.
    for (code, text) in [(KeyCode::A, "ą"), (KeyCode::Q, "@"), (KeyCode::U, "ґ")] {
        let e = typed(code, text, altgr);
        assert!(e.produces_character_on(desktop), "{text}");
        assert!(KeyInput::from_event_on(&e, desktop).types_text);
        let shifted = typed(
            code,
            text,
            altgr | ModifierSet::SHIFT | ModifierSet::CAPS_LOCK,
        );
        assert!(shifted.produces_character_on(desktop));
        // The Mac unchanged: Control held never types.
        assert!(!e.produces_character());
        assert!(!e.produces_character_on(Platform::Mac));
        assert!(!KeyInput::from_event(&e).types_text);
    }
    // Shortcuts still don't type: Ctrl alone, Win with AltGr, Ctrl+Alt with a control character
    // or nothing, a key-up.
    assert!(!typed(KeyCode::C, "c", ModifierSet::CONTROL).produces_character_on(desktop));
    assert!(!typed(KeyCode::C, "\u{3}", ModifierSet::CONTROL).produces_character_on(desktop));
    assert!(!typed(KeyCode::C, "\u{3}", altgr).produces_character_on(desktop));
    assert!(!typed(KeyCode::C, "", altgr).produces_character_on(desktop));
    assert!(!typed(KeyCode::Q, "@", altgr | ModifierSet::COMMAND).produces_character_on(desktop));
    assert!(!typed(KeyCode::Q, "@", ModifierSet::COMMAND).produces_character_on(desktop));
    let mut up = typed(KeyCode::Q, "@", altgr);
    up.kind = KeyEventKind::Up;
    assert!(!up.produces_character_on(desktop));
    // What the Mac types, the desktop types.
    assert!(typed(KeyCode::A, "a", ModifierSet::EMPTY).produces_character_on(desktop));
    assert!(typed(KeyCode::TWO, "™", ModifierSet::OPTION).produces_character_on(desktop));

    // In a session: on the desktop the paw pops "@" and the brain counts it as typing; on the
    // Mac neither.
    let run = |catalog: Arc<BehaviorCatalog>, layout| {
        let mut v = CatSession::new(
            KeyboardGeometry::make(layout),
            BrainConfig::for_platform(catalog.platform()),
            None,
            catalog,
        );
        v.advance(0.3, 60.0);
        let mut popped: Vec<String> = vec![];
        for _ in 0..14 {
            let at = v.now();
            let mut e = typed(KeyCode::Q, "@", altgr);
            e.time = at;
            v.handle(e.clone());
            e.kind = KeyEventKind::Up;
            e.time = at + 0.05;
            for _ in 0..12 {
                v.advance(1.0 / 60.0, 60.0);
                for p in v.popups() {
                    if !popped.contains(&p.text) {
                        popped.push(p.text.clone());
                    }
                }
            }
            v.handle(e);
        }
        let now = v.now();
        let wpm = v.cat().brain.facts().metrics.wpm(now);
        (popped, wpm)
    };
    let (popped, wpm) = run(desktop_catalog(), PhysicalLayout::PcIso);
    assert_eq!(popped, vec!["@".to_string()]);
    assert!(wpm.is_some(), "AltGr text counts toward the typing speed");
    let (popped, wpm) = run(BehaviorCatalog::standard(), PhysicalLayout::Iso);
    assert!(popped.is_empty());
    assert_eq!(wpm, None);
}
