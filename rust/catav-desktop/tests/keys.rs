//! The keyboard on Windows and Linux: the pure parts on any OS (the table from the OS's physical
//! keys to the core's, the key machine that makes the cat's key events, Windows' Raw Input
//! records and its synthetic Ctrl before AltGr, the key state `ToUnicodeEx` is asked with, the
//! Caps Lock tracker, the evdev keyboard test and the access state), and on Linux the xkbcommon
//! translator and the evdev constants against the kernel's (through the `evdev` crate).
//!
//! The OS's text calls (`ToUnicodeEx`, xkbcommon) sit behind `keys::Translator`, so the tests here
//! drive the machine with fake translators that answer as the OS would.

use catav_core::behavior::gesture::Gesture;
use catav_core::behavior::settings_storage::MemoryStorage;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyCap, KeyboardGeometry, PhysicalLayout};
use catav_core::platform::Platform;
use catav_core::session::CatSession;
use catav_core::stats::LocalDay;
use catav_desktop::keys::linux::{Message, access, is_keyboard, press, sysfs_keyboard};
use catav_desktop::keys::table::evdev_codes as ev;
use catav_desktop::keys::table::{self, ISO_SCANCODE};
use catav_desktop::keys::windows::{
    CapsTracker, RI_KEY_BREAK, RI_KEY_E0, RI_KEY_E1, RawKeyboard, RawKeys, WinKey, async_vk,
    key_state, turn_events, vk,
};
use catav_desktop::keys::{Keyboard, KeyboardAccess, Press, Translator, typed_text};
use catav_shell::app::Desktop;
use catav_shell::prefs::AppPrefs;
use std::collections::HashMap;

const DAY: LocalDay = LocalDay {
    year: 2026,
    month: 12,
    day: 4,
};

const LAYOUTS: [PhysicalLayout; 2] = [PhysicalLayout::PcAnsi, PhysicalLayout::PcIso];

/// The cap that is exactly `code` (no alias: `KeyboardGeometry::cap` would find a key for a
/// wrong code too, desktop map §7.4).
fn exact(g: &KeyboardGeometry, code: KeyCode) -> KeyCap {
    *g.keys
        .iter()
        .find(|k| k.code == code)
        .unwrap_or_else(|| panic!("no cap is exactly {code:?} on {:?}", g.layout))
}

// MARK: - Fake translators (the OS's answers)

/// What a fake OS types for a key: by the core code it maps to on ANSI, plain, with Shift, and
/// with AltGr (German "@" on Q, Polish "ł" on L and "ć" on C), and the control character Ctrl
/// gives (as `ToUnicodeEx` and xkbcommon do).
fn os_text(code: KeyCode, held: &[KeyCode], caps: bool) -> String {
    let altgr = held.contains(&KeyCode::RIGHT_OPTION);
    let ctrl = held.contains(&KeyCode::CONTROL) || held.contains(&KeyCode::RIGHT_CONTROL);
    let shift = held.contains(&KeyCode::LEFT_SHIFT) || held.contains(&KeyCode::RIGHT_SHIFT);
    let letters: HashMap<KeyCode, char> = [
        (KeyCode::A, 'a'),
        (KeyCode::C, 'c'),
        (KeyCode::L, 'l'),
        (KeyCode::Q, 'q'),
        (KeyCode::S, 's'),
        (KeyCode::V, 'v'),
    ]
    .into();
    if altgr {
        return match code {
            KeyCode::Q => "@",
            KeyCode::L => "ł",
            KeyCode::C => "ć",
            _ => "",
        }
        .to_string();
    }
    if let Some(&c) = letters.get(&code) {
        if ctrl {
            // Ctrl+letter: the letter's control character (Ctrl+C is U+0003).
            return char::from(c as u8 - b'a' + 1).to_string();
        }
        return if shift ^ caps {
            c.to_uppercase().to_string()
        } else {
            c.to_string()
        };
    }
    match code {
        KeyCode::ONE if shift => "!",
        KeyCode::ONE => "1",
        KeyCode::SPACE => " ",
        KeyCode::RETURN => "\r",
        KeyCode::TAB => "\t",
        KeyCode::DELETE => "\u{8}",
        KeyCode::ESCAPE => "\u{1b}",
        _ => "",
    }
    .to_string()
}

/// A Linux-like translator: evdev codes, the table, Caps Lock toggled by its key, every call
/// recorded (the press and the modifier keys held before the key).
#[derive(Default)]
struct FakeEvdev {
    caps: bool,
    calls: Vec<(u16, Press, Vec<KeyCode>)>,
}

impl Translator for FakeEvdev {
    type Key = u16;

    fn code(&self, key: u16, layout: PhysicalLayout) -> Option<KeyCode> {
        table::from_evdev(key, layout)
    }

    fn is_iso_key(&self, key: u16) -> bool {
        key == ev::KEY_102ND
    }

    fn translate(&mut self, key: u16, press: Press, held: &[KeyCode], _text: bool) -> String {
        self.calls.push((key, press, held.to_vec()));
        if key == ev::KEY_CAPSLOCK && press == Press::Down {
            self.caps = !self.caps;
        }
        if press == Press::Up {
            return String::new();
        }
        match table::from_evdev(key, PhysicalLayout::PcAnsi) {
            Some(code) => os_text(code, held, self.caps),
            None => String::new(),
        }
    }

    fn caps_lock(&self) -> bool {
        self.caps
    }
}

/// A Windows-like translator: set-1 scan codes and the E0 flag through the table, the text as
/// `ToUnicodeEx` would give it.
#[derive(Default)]
struct FakeWin {
    caps: bool,
}

impl Translator for FakeWin {
    type Key = WinKey;

    fn code(&self, key: WinKey, layout: PhysicalLayout) -> Option<KeyCode> {
        table::from_scancode(key.scancode, key.extended, layout)
    }

    fn is_iso_key(&self, key: WinKey) -> bool {
        key.scancode == ISO_SCANCODE && !key.extended
    }

    fn translate(&mut self, key: WinKey, press: Press, held: &[KeyCode], _text: bool) -> String {
        if press == Press::Up {
            return String::new();
        }
        match table::from_scancode(key.scancode, key.extended, PhysicalLayout::PcAnsi) {
            Some(code) => os_text(code, held, self.caps),
            None => String::new(),
        }
    }

    fn caps_lock(&self) -> bool {
        self.caps
    }
}

// MARK: - The table

/// Review Focus 2: on an ISO keyboard the paw lands on the key pressed. The top-left key
/// (set-1 0x29, `KEY_GRAVE`) is `ISO_SECTION` there, and the 102nd key left of Z (0x56,
/// `KEY_102ND`) is `GRAVE`, each at its own place on the PC ISO keyboard; on ANSI the top-left
/// key is `GRAVE`. A keyboard taken for ANSI turns ISO at its first 102nd key, before that key
/// is mapped.
#[test]
fn iso_keys_map_by_physical_position() {
    let iso = KeyboardGeometry::make(PhysicalLayout::PcIso);
    let ansi = KeyboardGeometry::make(PhysicalLayout::PcAnsi);
    let one = exact(&iso, KeyCode::ONE);
    let z = exact(&iso, KeyCode::Z);
    let shift = exact(&iso, KeyCode::LEFT_SHIFT);
    let quote = exact(&iso, KeyCode::QUOTE);

    let windows = (
        table::from_scancode(0x29, false, PhysicalLayout::PcIso),
        table::from_scancode(ISO_SCANCODE, false, PhysicalLayout::PcIso),
        table::from_scancode(0x2B, false, PhysicalLayout::PcIso),
    );
    let linux = (
        table::from_evdev(ev::KEY_GRAVE, PhysicalLayout::PcIso),
        table::from_evdev(ev::KEY_102ND, PhysicalLayout::PcIso),
        table::from_evdev(ev::KEY_BACKSLASH, PhysicalLayout::PcIso),
    );
    for (top_left, left_of_z, hash) in [windows, linux] {
        // The top-left key: the first of the number row, left of 1.
        let top_left = exact(&iso, top_left.unwrap());
        assert_eq!(top_left.code, KeyCode::ISO_SECTION);
        assert_eq!(top_left.rect.min_x(), 0.0);
        assert_eq!(top_left.rect.min_y(), one.rect.min_y());
        assert_eq!(top_left.rect.max_x(), one.rect.min_x());
        // The key left of Z: between the short left Shift and Z.
        let left_of_z = exact(&iso, left_of_z.unwrap());
        assert_eq!(left_of_z.code, KeyCode::GRAVE);
        assert_eq!(left_of_z.rect.min_y(), z.rect.min_y());
        assert_eq!(left_of_z.rect.min_x(), shift.rect.max_x());
        assert_eq!(left_of_z.rect.max_x(), z.rect.min_x());
        // The ISO "#" key: right of the quote, on the home row (above Return on ANSI).
        let hash = exact(&iso, hash.unwrap());
        assert_eq!(hash.code, KeyCode::BACKSLASH);
        assert_eq!(hash.rect.min_y(), quote.rect.min_y());
        assert_eq!(hash.rect.min_x(), quote.rect.max_x());
    }

    // ANSI: the top-left key is GRAVE, the first of the number row.
    for top_left in [
        table::from_scancode(0x29, false, PhysicalLayout::PcAnsi),
        table::from_evdev(ev::KEY_GRAVE, PhysicalLayout::PcAnsi),
    ] {
        let cap = exact(&ansi, top_left.unwrap());
        assert_eq!(cap.code, KeyCode::GRAVE);
        assert_eq!(cap.rect.min_x(), 0.0);
        assert_eq!(cap.rect.min_y(), exact(&ansi, KeyCode::ONE).rect.min_y());
    }

    // The key machine: taken for ANSI, the keyboard turns ISO at its first 102nd key (Linux and
    // Windows), and the top-left key follows.
    let mut linux = Keyboard::new(FakeEvdev::default(), PhysicalLayout::PcAnsi);
    let e = linux.key(ev::KEY_GRAVE, Press::Down, 0.0).unwrap();
    assert_eq!(e.code, KeyCode::GRAVE);
    linux.key(ev::KEY_GRAVE, Press::Up, 0.1);
    assert_eq!(linux.layout(), PhysicalLayout::PcAnsi);
    let e = linux.key(ev::KEY_102ND, Press::Down, 0.2).unwrap();
    assert_eq!(linux.layout(), PhysicalLayout::PcIso);
    assert_eq!(e.code, KeyCode::GRAVE);
    linux.key(ev::KEY_102ND, Press::Up, 0.3);
    let e = linux.key(ev::KEY_GRAVE, Press::Down, 0.4).unwrap();
    assert_eq!(e.code, KeyCode::ISO_SECTION);

    let key = |scancode| WinKey {
        scancode,
        extended: false,
        vkey: 0,
    };
    let mut windows = Keyboard::new(FakeWin::default(), PhysicalLayout::PcAnsi);
    assert_eq!(
        windows.key(key(0x29), Press::Down, 0.0).unwrap().code,
        KeyCode::GRAVE
    );
    windows.key(key(0x29), Press::Up, 0.1);
    // A key-up of the 102nd key (one held before the app started) doesn't decide the layout.
    assert!(windows.key(key(ISO_SCANCODE), Press::Up, 0.15).is_none());
    assert_eq!(windows.layout(), PhysicalLayout::PcAnsi);
    let e = windows.key(key(ISO_SCANCODE), Press::Down, 0.2).unwrap();
    assert_eq!(
        (windows.layout(), e.code),
        (PhysicalLayout::PcIso, KeyCode::GRAVE)
    );
    windows.key(key(ISO_SCANCODE), Press::Up, 0.3);
    assert_eq!(
        windows.key(key(0x29), Press::Down, 0.4).unwrap().code,
        KeyCode::ISO_SECTION
    );
}

/// Every OS key the table maps has a key on the cat's PC keyboard (a cap, maybe through the
/// geometry's aliases: keypad digits on the number row, Home on ←) or a slot in the top strip
/// (Escape, F1–F19), on ANSI and ISO; the keys a PC has and the cat's keyboard can't show
/// (Insert, Print Screen, Scroll Lock, Pause, Menu, Num Lock) map to nothing, so no paw moves.
#[test]
fn every_mapped_key_has_a_cap() {
    for layout in LAYOUTS {
        let g = KeyboardGeometry::make(layout);
        let has_place = |code: KeyCode| g.cap(code).is_some() || g.strip_target(code).is_some();
        let mut mapped = 0;
        for scancode in 0..0x80u16 {
            for extended in [false, true] {
                if let Some(code) = table::from_scancode(scancode, extended, layout) {
                    assert!(
                        has_place(code),
                        "{layout:?}: scancode {scancode:#04x} (E0 {extended}) → {code:?}"
                    );
                    mapped += 1;
                }
            }
        }
        // Escape to F10 (68), the keypad's 13 and its =, the 102nd key, F11–F19, JIS's two,
        // and 15 with E0.
        assert_eq!(mapped, 109, "{layout:?}: scan codes mapped");
        let mut mapped = 0;
        for code in 0..0x300u16 {
            if let Some(key) = table::from_evdev(code, layout) {
                assert!(has_place(key), "{layout:?}: evdev {code} → {key:?}");
                mapped += 1;
            }
        }
        assert_eq!(mapped, 109, "{layout:?}: evdev codes mapped");

        // Every key of the cat's keyboard can be pressed from a PC.
        for cap in &g.keys {
            let reached = (0..0x80u16).any(|s| {
                [false, true]
                    .iter()
                    .any(|&x| table::from_scancode(s, x, layout) == Some(cap.code))
            });
            assert!(reached, "{layout:?}: no scan code reaches {:?}", cap.code);
            let reached = (0..0x300u16).any(|c| table::from_evdev(c, layout) == Some(cap.code));
            assert!(reached, "{layout:?}: no evdev code reaches {:?}", cap.code);
        }

        // The PC keys the cat's keyboard leaves out.
        for (scancode, extended) in [
            (0x52, true),  // Insert
            (0x37, true),  // Print Screen
            (0x46, false), // Scroll Lock
            (0x45, false), // Num Lock (and Pause's second byte)
            (0x5D, true),  // Menu
        ] {
            assert_eq!(table::from_scancode(scancode, extended, layout), None);
        }
        for code in [
            ev::KEY_INSERT,
            ev::KEY_SYSRQ,
            ev::KEY_SCROLLLOCK,
            ev::KEY_PAUSE,
            ev::KEY_COMPOSE,
            ev::KEY_NUMLOCK,
        ] {
            assert_eq!(table::from_evdev(code, layout), None, "evdev {code}");
        }
        // F1–F19 go to the strip; F20 and up don't exist on the core's keyboard.
        assert_eq!(table::from_scancode(0x3B, false, layout), Some(KeyCode::F1));
        assert_eq!(
            table::from_scancode(0x6A, false, layout),
            Some(KeyCode::F19)
        );
        assert_eq!(table::from_evdev(ev::KEY_F19, layout), Some(KeyCode::F19));
        assert_eq!(table::from_scancode(0x6B, false, layout), None);
    }
}

/// evdev's codes 1–88 are the XT set-1 scan codes (the kernel's `atkbd` table is laid out so),
/// so the two columns of the table name the same key for each of them; past the main block the
/// extended keys have codes of their own (Right Ctrl: E0 1D, evdev 97), which agree too.
#[test]
fn evdev_and_scancode_tables_agree_on_the_main_block() {
    for layout in LAYOUTS {
        for code in 1..=88u16 {
            assert_eq!(
                table::from_evdev(code, layout),
                table::from_scancode(code, false, layout),
                "{layout:?}: evdev {code} and set-1 {code:#04x}"
            );
        }
        // The letters, digits and punctuation of the main block all map.
        for code in (2..=13).chain(16..=27).chain(30..=41).chain(43..=53) {
            assert!(table::from_evdev(code, layout).is_some(), "{code}");
        }
        for (scancode, evdev) in [
            (0x1C, ev::KEY_KPENTER),
            (0x1D, ev::KEY_RIGHTCTRL),
            (0x35, ev::KEY_KPSLASH),
            (0x38, ev::KEY_RIGHTALT),
            (0x47, ev::KEY_HOME),
            (0x48, ev::KEY_UP),
            (0x49, ev::KEY_PAGEUP),
            (0x4B, ev::KEY_LEFT),
            (0x4D, ev::KEY_RIGHT),
            (0x4F, ev::KEY_END),
            (0x50, ev::KEY_DOWN),
            (0x51, ev::KEY_PAGEDOWN),
            (0x53, ev::KEY_DELETE),
            (0x5B, ev::KEY_LEFTMETA),
            (0x5C, ev::KEY_RIGHTMETA),
        ] {
            let key = table::from_scancode(scancode, true, layout);
            assert!(key.is_some(), "E0 {scancode:#04x}");
            assert_eq!(key, table::from_evdev(evdev, layout), "E0 {scancode:#04x}");
        }
        // The extended flag tells the arrows from the keypad's digits, and Right Ctrl from
        // the left.
        assert_eq!(
            table::from_scancode(0x48, false, layout),
            Some(KeyCode::KEYPAD8)
        );
        assert_eq!(
            table::from_scancode(0x48, true, layout),
            Some(KeyCode::UP_ARROW)
        );
        assert_eq!(
            table::from_scancode(0x1D, false, layout),
            Some(KeyCode::CONTROL)
        );
        assert_eq!(
            table::from_scancode(0x1D, true, layout),
            Some(KeyCode::RIGHT_CONTROL)
        );
        assert_eq!(
            table::from_scancode(0x5B, true, layout),
            Some(KeyCode::COMMAND)
        );
    }
}

// MARK: - AltGr (Review Focus 1, the OS half)

fn raw(make_code: u16, flags: u16, vkey: u16, time: u32) -> RawKeyboard {
    RawKeyboard {
        make_code,
        flags,
        vkey,
        time,
    }
}

/// The cat's events for a recorded Raw Input sequence, as the app makes them: each record a
/// loop turn of its own at `time` ms (its app time too), then a last turn once the held-back
/// Ctrl's grace has passed; the OS can't say which keys are down (no key is let go as lost).
fn windows_events(records: &[RawKeyboard]) -> Vec<KeyEvent> {
    let mut filter = RawKeys::new();
    let mut keyboard = Keyboard::new(FakeWin::default(), PhysicalLayout::PcAnsi);
    let mut out = vec![];
    let mut last = 0.0;
    for r in records {
        let t = f64::from(r.time) / 1000.0;
        let keys = filter.turn(&[*r], t);
        out.extend(turn_events(&mut keyboard, &keys, |_, _| None, t));
        last = t;
    }
    let end = last + 1.0;
    let keys = filter.turn(&[], end);
    out.extend(turn_events(&mut keyboard, &keys, |_, _| None, end));
    assert_eq!(filter.deadline(), None);
    out
}

/// AltGr+`code` (`scancode`) recorded as Raw Input on a layout with AltGr: Windows' synthetic
/// left Ctrl (set-1 0x1D, no E0) and the right Alt (E0 38) in the same tick, the key, then both
/// released together.
fn altgr(scancode: u16, vkey: u16, t: u32) -> Vec<RawKeyboard> {
    vec![
        raw(0x1D, 0, vk::CONTROL, t),
        raw(0x38, RI_KEY_E0, vk::MENU, t),
        raw(scancode, 0, vkey, t + 90),
        raw(scancode, RI_KEY_BREAK, vkey, t + 160),
        raw(0x1D, RI_KEY_BREAK, vk::CONTROL, t + 230),
        raw(0x38, RI_KEY_E0 | RI_KEY_BREAK, vk::MENU, t + 230),
    ]
}

/// How many times the desktop cat picks up a chip (its Copy reaction) for `events`.
fn chips(events: &[KeyEvent]) -> usize {
    let desktop = Desktop::new();
    let prefs = AppPrefs::desktop();
    let settings = desktop.load_settings(&MemoryStorage::new());
    let mut session: CatSession = desktop.session(&prefs, settings, PhysicalLayout::PcAnsi, 7);
    let pick_up = Gesture::pick_up_chip();
    let mut pending: Vec<KeyEvent> = events.to_vec();
    pending.reverse();
    let mut count = 0;
    for frame in 1..=240 {
        let t = 1.0 + f64::from(frame) / 30.0;
        while pending.last().is_some_and(|e| 1.0 + e.time <= t) {
            let mut e = pending.pop().unwrap();
            e.time += 1.0;
            session.handle(e);
        }
        count += session
            .step_to(t)
            .output
            .gestures
            .iter()
            .filter(|g| **g == pick_up)
            .count();
    }
    count
}

/// Review Focus 1 (the OS half): AltGr text counts as typing on Windows. The synthetic left Ctrl
/// Windows sends before AltGr is dropped from the recorded Raw Input, so German AltGr+Q ("@")
/// and Polish AltGr+L ("ł") and AltGr+C ("ć") come as the right Alt and the key, with the text
/// `ToUnicodeEx` gives: the desktop's statistics count them as typed characters (keys and
/// speed), and AltGr+C is no Copy. A real Ctrl+C is still a shortcut that types nothing; and a
/// synthetic Ctrl that slipped through (out of its tick) leaves Ctrl+Alt with the text, which
/// the core's desktop rule counts as typing all the same.
#[test]
fn altgr_text_counts_as_typing() {
    // German AltGr+Q.
    let events = windows_events(&altgr(0x10, 0x51, 1000));
    let kinds: Vec<(KeyEventKind, KeyCode)> = events.iter().map(|e| (e.kind, e.code)).collect();
    assert_eq!(
        kinds,
        [
            (
                KeyEventKind::FlagsChanged { is_down: true },
                KeyCode::RIGHT_OPTION
            ),
            (KeyEventKind::Down, KeyCode::Q),
            (KeyEventKind::Up, KeyCode::Q),
            (
                KeyEventKind::FlagsChanged { is_down: false },
                KeyCode::RIGHT_OPTION
            ),
        ],
        "no Ctrl: the synthetic one is dropped, down and up"
    );
    let at = &events[1];
    assert_eq!(at.characters, "@");
    assert_eq!(at.modifiers, ModifierSet::OPTION);
    assert!(at.produces_character_on(Platform::Desktop));

    // The other order (right Alt first) and Polish: "ł", "ć".
    let mut reversed = altgr(0x26, 0x4C, 3000);
    reversed.swap(0, 1);
    for (records, text) in [(reversed, "ł"), (altgr(0x2E, 0x43, 5000), "ć")] {
        let events = windows_events(&records);
        assert!(events.iter().all(|e| e.code != KeyCode::CONTROL));
        let down = events
            .iter()
            .find(|e| e.kind == KeyEventKind::Down)
            .unwrap();
        assert_eq!(
            (down.characters.as_str(), down.modifiers),
            (text, ModifierSet::OPTION)
        );
    }

    // The desktop's statistics: twenty AltGr+L in four seconds are twenty keys and a speed.
    let mut records = vec![];
    for i in 0..20 {
        records.extend(altgr(0x26, 0x4C, 10_000 + i * 300));
    }
    let events = windows_events(&records);
    let mut stats = Desktop::new().stats();
    for e in &events {
        stats.record_key(e, DAY, e.time);
    }
    assert_eq!(stats.report(DAY).unwrap().today.keys, 20);
    assert!(
        stats.wpm(16.5).is_some(),
        "AltGr text feeds the typing speed"
    );

    // AltGr+C ("ć") is no Copy; a real left Ctrl and C is, and types nothing.
    assert_eq!(chips(&windows_events(&altgr(0x2E, 0x43, 0))), 0);
    let copy = windows_events(&[
        raw(0x1D, 0, vk::CONTROL, 0),
        raw(0x2E, 0, 0x43, 150),
        raw(0x2E, RI_KEY_BREAK, 0x43, 250),
        raw(0x1D, RI_KEY_BREAK, vk::CONTROL, 400),
    ]);
    let kinds: Vec<(KeyEventKind, KeyCode)> = copy.iter().map(|e| (e.kind, e.code)).collect();
    assert_eq!(
        kinds,
        [
            (
                KeyEventKind::FlagsChanged { is_down: true },
                KeyCode::CONTROL
            ),
            (KeyEventKind::Down, KeyCode::C),
            (KeyEventKind::Up, KeyCode::C),
            (
                KeyEventKind::FlagsChanged { is_down: false },
                KeyCode::CONTROL
            ),
        ]
    );
    let c = &copy[1];
    assert_eq!(
        (c.characters.as_str(), c.modifiers),
        ("", ModifierSet::CONTROL)
    );
    assert!(!c.produces_character_on(Platform::Desktop));
    assert_eq!(chips(&copy), 1);
    let mut stats = Desktop::new().stats();
    for _ in 0..20 {
        for e in &copy {
            stats.record_key(e, DAY, e.time);
        }
    }
    assert_eq!(stats.wpm(1.0), None, "Ctrl+C types nothing");

    // A synthetic Ctrl out of its tick isn't recognised: Ctrl+Alt+Q with "@" (as Windows itself
    // reports AltGr) is still typing, by the core's desktop rule, and still no shortcut.
    let mut late = altgr(0x2E, 0x43, 8000);
    late[0].time -= 100;
    let events = windows_events(&late);
    let down = events
        .iter()
        .find(|e| e.kind == KeyEventKind::Down)
        .unwrap();
    assert_eq!(down.modifiers, ModifierSet::CONTROL | ModifierSet::OPTION);
    assert!(down.produces_character_on(Platform::Desktop));
    assert_eq!(chips(&events), 0);
}

/// Raw Input's records that aren't keys: Pause's E1 prefix and the byte after it, the fake
/// shifts around Print Screen and the keypad (E0 2A, E0 36, `VK_SHIFT` with a keypad scan code),
/// a simulated scan code (0x200), overruns; a left Ctrl alone is held back until the next record
/// or its grace (20 ms) and then let through.
#[test]
fn raw_input_drops_what_isnt_a_key() {
    let mut f = RawKeys::new();
    // Pause: E1 1D, 45 (down), E1 9D, C5 (up).
    assert!(f.push(raw(0x1D, RI_KEY_E1, vk::PAUSE, 0), 0.0).is_empty());
    assert!(f.push(raw(0x45, 0, vk::PAUSE, 0), 0.0).is_empty());
    assert!(
        f.push(raw(0x1D, RI_KEY_E1 | RI_KEY_BREAK, vk::PAUSE, 0), 0.0)
            .is_empty()
    );
    assert!(
        f.push(raw(0x45, RI_KEY_BREAK, vk::PAUSE, 0), 0.0)
            .is_empty()
    );
    // Print Screen with its fake shift.
    assert!(f.push(raw(0x2A, RI_KEY_E0, 0xFF, 5), 0.005).is_empty());
    let keys = f.push(raw(0x37, RI_KEY_E0, vk::SNAPSHOT, 5), 0.005);
    assert_eq!(
        keys,
        [(
            WinKey {
                scancode: 0x37,
                extended: true,
                vkey: vk::SNAPSHOT
            },
            Press::Down
        )]
    );
    assert!(
        f.push(raw(0x36, RI_KEY_E0 | RI_KEY_BREAK, 0xFF, 6), 0.006)
            .is_empty()
    );
    // The keypad's fake Shift release (Shift held, Num Lock on): VK_SHIFT with the key's code.
    assert!(
        f.push(raw(0x47, RI_KEY_BREAK, vk::SHIFT, 7), 0.007)
            .is_empty()
    );
    // A simulated scan code; an overrun; no scan code.
    assert!(f.push(raw(0x21D, 0, vk::CONTROL, 8), 0.008).is_empty());
    assert!(f.push(raw(0xFF, 0, 0xFF, 8), 0.008).is_empty());
    assert!(f.push(raw(0, 0, 0xAD, 8), 0.008).is_empty());
    // A real Shift goes through.
    assert_eq!(f.push(raw(0x2A, 0, vk::SHIFT, 9), 0.009).len(), 1);

    // A left Ctrl alone: held back, then let go at its grace.
    assert!(f.push(raw(0x1D, 0, vk::CONTROL, 100), 0.1).is_empty());
    assert_eq!(f.deadline(), Some(0.1 + RawKeys::GRACE));
    assert!(f.flush(0.105).is_empty());
    let keys = f.flush(0.1 + RawKeys::GRACE);
    assert_eq!(keys.len(), 1);
    assert_eq!((keys[0].0.scancode, keys[0].1), (0x1D, Press::Down));
    assert_eq!(f.deadline(), None);
    // Its repeats while held come one by one, each let go by the next record.
    assert!(f.push(raw(0x1D, 0, vk::CONTROL, 600), 0.6).is_empty());
    let keys = f.push(raw(0x1D, 0, vk::CONTROL, 633), 0.633);
    assert_eq!(keys.len(), 1);
    let keys = f.push(raw(0x1D, RI_KEY_BREAK, vk::CONTROL, 700), 0.7);
    assert_eq!(
        keys.iter().map(|k| k.1).collect::<Vec<_>>(),
        [Press::Down, Press::Up]
    );
}

/// Windows' synthetic left Ctrl, down and up, never leaves the filter, before the right Alt or
/// after it; the keys around it come through in order. Were its up never to come, a real left
/// Ctrl's up after AltGr's release still goes through.
#[test]
fn the_synthetic_ctrl_never_leaves_the_filter() {
    for later in [
        vec![
            raw(0x1D, 0, vk::CONTROL, 4600),
            raw(0x2E, 0, 0x43, 4700),
            raw(0x2E, RI_KEY_BREAK, 0x43, 4750),
            raw(0x1D, RI_KEY_BREAK, vk::CONTROL, 4800),
        ],
        vec![
            raw(0x1D, 0, vk::CONTROL, 4600),
            raw(0x1D, RI_KEY_BREAK, vk::CONTROL, 4700),
        ],
    ] {
        let mut no_up = altgr(0x10, 0x51, 4000);
        no_up.remove(4);
        no_up.extend(later);
        let mut f = RawKeys::new();
        let mut keys = vec![];
        for r in &no_up {
            let t = f64::from(r.time) / 1000.0;
            keys.extend(f.turn(&[*r], t));
        }
        let ctrl: Vec<Press> = keys
            .iter()
            .filter(|(k, _)| (k.scancode, k.extended) == (0x1D, false))
            .map(|(_, p)| *p)
            .collect();
        assert_eq!(ctrl, [Press::Down, Press::Up], "the real Ctrl, down and up");
    }

    let mut reversed = altgr(0x10, 0x51, 3000);
    reversed.swap(0, 1);
    for records in [altgr(0x10, 0x51, 2000), reversed] {
        let mut f = RawKeys::new();
        let mut keys = vec![];
        for r in &records {
            let t = f64::from(r.time) / 1000.0;
            keys.extend(f.turn(&[*r], t));
        }
        keys.extend(f.flush(10.0));
        let keys: Vec<(u16, bool, Press)> = keys
            .iter()
            .map(|(k, p)| (k.scancode, k.extended, *p))
            .collect();
        assert_eq!(
            keys,
            [
                (0x38, true, Press::Down),
                (0x10, false, Press::Down),
                (0x10, false, Press::Up),
                (0x38, true, Press::Up)
            ]
        );
    }
}

/// The rule applies only on a layout with AltGr: on one without (US), Windows sends no
/// synthetic Ctrl, and a left Ctrl and right Alt pressed together are both kept. On an AltGr
/// layout, a real left Ctrl pressed and released while AltGr is held keeps its down and up; and
/// a right Alt in the loop turn after the held-back Ctrl's grace still finds it (the turn's
/// records go before the grace is checked).
#[test]
fn the_synthetic_ctrl_rule_needs_an_altgr_layout() {
    let keys_of = |f: &mut RawKeys, records: &[RawKeyboard]| {
        let mut keys = vec![];
        for r in records {
            keys.extend(f.turn(&[*r], f64::from(r.time) / 1000.0));
        }
        keys.extend(f.turn(&[], 100.0));
        keys.iter()
            .map(|(k, p)| (k.scancode, k.extended, *p))
            .collect::<Vec<_>>()
    };
    // US: the chord is kept, both keys, in order.
    let mut us = RawKeys::new();
    us.set_altgr(false);
    assert_eq!(
        keys_of(&mut us, &altgr(0x10, 0x51, 1000)),
        [
            (0x1D, false, Press::Down),
            (0x38, true, Press::Down),
            (0x10, false, Press::Down),
            (0x10, false, Press::Up),
            (0x1D, false, Press::Up),
            (0x38, true, Press::Up)
        ]
    );
    assert_eq!(us.deadline(), None, "nothing held back");

    // German: a real left Ctrl pressed and released during AltGr, then C (AltGr+C).
    let mut de = RawKeys::new();
    let records = [
        raw(0x1D, 0, vk::CONTROL, 2000),
        raw(0x38, RI_KEY_E0, vk::MENU, 2000),
        raw(0x1D, 0, vk::CONTROL, 2200),
        raw(0x1D, RI_KEY_BREAK, vk::CONTROL, 2300),
        raw(0x2E, 0, 0x43, 2350),
        raw(0x2E, RI_KEY_BREAK, 0x43, 2360),
        raw(0x1D, RI_KEY_BREAK, vk::CONTROL, 2400),
        raw(0x38, RI_KEY_E0 | RI_KEY_BREAK, vk::MENU, 2400),
    ];
    assert_eq!(
        keys_of(&mut de, &records),
        [
            (0x38, true, Press::Down),
            (0x1D, false, Press::Down),
            (0x1D, false, Press::Up),
            (0x2E, false, Press::Down),
            (0x2E, false, Press::Up),
            (0x38, true, Press::Up)
        ],
        "the real Ctrl's up when it came, before C"
    );

    // A turn late: the left Ctrl was taken at 0 s, the right Alt (same tick) comes in a turn at
    // 30 ms, past the grace. Its records go first: the Ctrl is still found, and dropped.
    let mut late = RawKeys::new();
    assert!(late.turn(&[raw(0x1D, 0, vk::CONTROL, 500)], 0.0).is_empty());
    let keys = late.turn(&[raw(0x38, RI_KEY_E0, vk::MENU, 500)], 0.03);
    assert_eq!(
        keys.iter()
            .map(|(k, p)| (k.scancode, *p))
            .collect::<Vec<_>>(),
        [(0x38, Press::Down)]
    );
    // A session change forgets what was in flight but the layout.
    late.reset();
    assert!(late.turn(&[raw(0x1D, 0, vk::CONTROL, 900)], 1.0).is_empty());
}

/// Lost key-ups (Windows: keys released on the secure desktop, the lock screen or in an
/// elevated window): before each key down, the keys held that the OS says are up are let go,
/// a modifier with a flags change and a key with its up, so Ctrl and Win don't stay held and
/// the next key types its text. A key whose up is queued later in the same turn isn't let go
/// early (its own up comes); a key the OS can't tell about is kept; at a session change every
/// key is let go.
#[test]
fn lost_key_ups_are_let_go() {
    let key = |scancode: u16, extended: bool, vkey: u16| WinKey {
        scancode,
        extended,
        vkey,
    };
    let ctrl = key(0x1D, false, vk::CONTROL);
    let win = key(0x5B, true, vk::LWIN);
    let l = key(0x26, false, 0x4C);
    let a = key(0x1E, false, 0x41);
    let shift = key(0x2A, false, vk::SHIFT);
    let mut kb = Keyboard::new(FakeWin::default(), PhysicalLayout::PcAnsi);
    let all_down = |_: KeyCode, _: WinKey| Some(true);

    // Ctrl held, then Win+L locks the screen: the ups happen where Raw Input doesn't reach.
    let down = [(ctrl, Press::Down), (win, Press::Down), (l, Press::Down)];
    let events = turn_events(&mut kb, &down, all_down, 1.0);
    assert_eq!(events.len(), 3);
    assert_eq!(kb.modifiers(), ModifierSet::CONTROL | ModifierSet::COMMAND);

    // Back, the first key: Ctrl, Win and L are up; they are let go before A, which types "a".
    let events = turn_events(&mut kb, &[(a, Press::Down)], |_, _| Some(false), 9.0);
    let kinds: Vec<(KeyEventKind, KeyCode)> = events.iter().map(|e| (e.kind, e.code)).collect();
    assert_eq!(
        kinds,
        [
            (
                KeyEventKind::FlagsChanged { is_down: false },
                KeyCode::CONTROL
            ),
            (
                KeyEventKind::FlagsChanged { is_down: false },
                KeyCode::COMMAND
            ),
            (KeyEventKind::Up, KeyCode::L),
            (KeyEventKind::Down, KeyCode::A),
        ]
    );
    let typed = events.last().unwrap();
    assert_eq!(
        (typed.characters.as_str(), typed.modifiers),
        ("a", ModifierSet::EMPTY)
    );
    assert!(typed.produces_character_on(Platform::Desktop));
    turn_events(&mut kb, &[(a, Press::Up)], |_, _| Some(false), 9.1);

    // A quick Shift+A in one turn: Shift is already up when A is handled, but its up is queued
    // after A, so A still types "A".
    let quick = [
        (shift, Press::Down),
        (a, Press::Down),
        (a, Press::Up),
        (shift, Press::Up),
    ];
    let events = turn_events(&mut kb, &quick, |_, _| Some(false), 10.0);
    let a_down = events
        .iter()
        .find(|e| e.kind == KeyEventKind::Down)
        .unwrap();
    assert_eq!(
        (a_down.characters.as_str(), a_down.modifiers),
        ("A", ModifierSet::SHIFT)
    );
    assert_eq!(kb.modifiers(), ModifierSet::EMPTY);

    // A key the OS can't tell about is kept.
    turn_events(&mut kb, &[(shift, Press::Down)], all_down, 11.0);
    let events = turn_events(&mut kb, &[(a, Press::Down)], |_, _| None, 11.1);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].modifiers, ModifierSet::SHIFT);

    // A session change: every key let go, oldest first; Caps Lock's key just leaves the record.
    turn_events(
        &mut kb,
        &[(key(0x3A, false, vk::CAPITAL), Press::Down)],
        all_down,
        12.0,
    );
    let events = kb.release_all(13.0);
    let kinds: Vec<(KeyEventKind, KeyCode)> = events.iter().map(|e| (e.kind, e.code)).collect();
    assert_eq!(
        kinds,
        [
            (
                KeyEventKind::FlagsChanged { is_down: false },
                KeyCode::LEFT_SHIFT
            ),
            (KeyEventKind::Up, KeyCode::A),
        ]
    );
    assert_eq!(kb.held().count(), 0);
    assert!(events.iter().all(|e| e.time == 13.0));

    // What GetAsyncKeyState is asked: the modifiers' sided keys, else the key's own.
    assert_eq!(async_vk(KeyCode::CONTROL, ctrl), Some(vk::LCONTROL));
    assert_eq!(
        async_vk(KeyCode::RIGHT_OPTION, key(0x38, true, vk::MENU)),
        Some(vk::RMENU)
    );
    assert_eq!(async_vk(KeyCode::COMMAND, win), Some(vk::LWIN));
    assert_eq!(async_vk(KeyCode::A, a), Some(0x41));
    assert_eq!(async_vk(KeyCode::A, key(0x1E, false, 0)), None);
    assert_eq!(async_vk(KeyCode::A, key(0x1E, false, 0xFF)), None);
}

// MARK: - The key machine and characters

/// Each key down carries the text the OS types for it with every modifier applied (asked of the
/// translator, which sees every event in order with the modifier keys held before it), minus
/// control characters; key-ups and modifiers carry none. Modifiers come as flags changes (their
/// repeats dropped), Caps Lock as one flags change per press with its new state, a down of a
/// key already down is its repeat, and an up of a key never seen down is dropped.
#[test]
fn characters_are_the_os_text_with_every_modifier() {
    let mut kb = Keyboard::new(FakeEvdev::default(), PhysicalLayout::PcAnsi);
    let mut events = vec![];
    let mut t = 0.0;
    let mut key = |kb: &mut Keyboard<FakeEvdev>, code, press| {
        t += 0.1;
        let e = kb.key(code, press, t);
        events.extend(e.clone());
        e
    };

    let a = key(&mut kb, ev::KEY_A, Press::Down).unwrap();
    assert_eq!((a.kind, a.characters.as_str()), (KeyEventKind::Down, "a"));
    assert!(!a.is_repeat);
    let a = key(&mut kb, ev::KEY_A, Press::Repeat).unwrap();
    assert_eq!((a.characters.as_str(), a.is_repeat), ("a", true));
    // Windows' repeats are downs again.
    let a = key(&mut kb, ev::KEY_A, Press::Down).unwrap();
    assert!(a.is_repeat);
    let up = key(&mut kb, ev::KEY_A, Press::Up).unwrap();
    assert_eq!((up.kind, up.characters.as_str()), (KeyEventKind::Up, ""));
    assert!(key(&mut kb, ev::KEY_A, Press::Up).is_none(), "never down");

    // Shift: a flags change, its repeats dropped; "A" with it.
    let shift = key(&mut kb, ev::KEY_LEFTSHIFT, Press::Down).unwrap();
    assert_eq!(
        (shift.kind, shift.modifiers, shift.characters.as_str()),
        (
            KeyEventKind::FlagsChanged { is_down: true },
            ModifierSet::SHIFT,
            ""
        )
    );
    assert!(key(&mut kb, ev::KEY_LEFTSHIFT, Press::Repeat).is_none());
    assert!(key(&mut kb, ev::KEY_LEFTSHIFT, Press::Down).is_none());
    let a = key(&mut kb, ev::KEY_A, Press::Down).unwrap();
    assert_eq!(
        (a.characters.as_str(), a.modifiers),
        ("A", ModifierSet::SHIFT)
    );
    key(&mut kb, ev::KEY_A, Press::Up);
    let shift = key(&mut kb, ev::KEY_LEFTSHIFT, Press::Up).unwrap();
    assert_eq!(
        (shift.kind, shift.modifiers),
        (
            KeyEventKind::FlagsChanged { is_down: false },
            ModifierSet::EMPTY
        )
    );

    // Caps Lock: one flags change a press, with its new state; its up and repeats are nothing.
    let caps = key(&mut kb, ev::KEY_CAPSLOCK, Press::Down).unwrap();
    assert_eq!(
        (caps.kind, caps.modifiers),
        (
            KeyEventKind::FlagsChanged { is_down: true },
            ModifierSet::CAPS_LOCK
        )
    );
    assert!(key(&mut kb, ev::KEY_CAPSLOCK, Press::Repeat).is_none());
    assert!(key(&mut kb, ev::KEY_CAPSLOCK, Press::Up).is_none());
    let a = key(&mut kb, ev::KEY_A, Press::Down).unwrap();
    assert_eq!(
        (a.characters.as_str(), a.modifiers),
        ("A", ModifierSet::CAPS_LOCK)
    );
    key(&mut kb, ev::KEY_A, Press::Up);
    let caps = key(&mut kb, ev::KEY_CAPSLOCK, Press::Down).unwrap();
    assert_eq!(
        (caps.kind, caps.modifiers),
        (
            KeyEventKind::FlagsChanged { is_down: false },
            ModifierSet::EMPTY
        )
    );
    key(&mut kb, ev::KEY_CAPSLOCK, Press::Up);

    // Control characters aren't text: Return, Tab, Backspace, Escape, Ctrl+A.
    for code in [ev::KEY_ENTER, ev::KEY_TAB, ev::KEY_BACKSPACE, ev::KEY_ESC] {
        let e = key(&mut kb, code, Press::Down).unwrap();
        assert_eq!(e.characters, "", "evdev {code}");
        key(&mut kb, code, Press::Up);
    }
    key(&mut kb, ev::KEY_LEFTCTRL, Press::Down);
    let a = key(&mut kb, ev::KEY_A, Press::Down).unwrap();
    assert_eq!(
        (a.characters.as_str(), a.modifiers),
        ("", ModifierSet::CONTROL)
    );
    key(&mut kb, ev::KEY_A, Press::Up);
    key(&mut kb, ev::KEY_LEFTCTRL, Press::Up);
    let space = key(&mut kb, ev::KEY_SPACE, Press::Down).unwrap();
    assert_eq!(space.characters, " ");
    assert!(space.produces_character_on(Platform::Desktop));
    key(&mut kb, ev::KEY_SPACE, Press::Up);

    // Keys the cat's keyboard hasn't got make no event, but their translator still sees them.
    let before = kb.translator().calls.len();
    assert!(key(&mut kb, ev::KEY_INSERT, Press::Down).is_none());
    assert_eq!(kb.translator().calls.len(), before + 1);

    // The translator saw every event, in order, with the modifier keys held before each.
    let calls = &kb.translator().calls;
    let shifted = calls
        .iter()
        .find(|(code, press, held)| *code == ev::KEY_A && *press == Press::Down && !held.is_empty())
        .unwrap();
    assert_eq!(shifted.2, [KeyCode::LEFT_SHIFT]);
    let presses: Vec<Press> = calls.iter().take(4).map(|c| c.1).collect();
    assert_eq!(
        presses,
        [Press::Down, Press::Repeat, Press::Repeat, Press::Up],
        "a down of a key already down is its repeat"
    );

    // Each event is stamped with the time it was handed.
    assert!(events.windows(2).all(|w| w[0].time < w[1].time));
    // And the text helper: control characters out, the rest kept.
    assert_eq!(typed_text("a\u{7f}b\r\u{1}ł".to_string()), "abł");
}

/// The key state `ToUnicodeEx` is asked with, built from the modifier keys held: AltGr (the
/// right Alt) is Ctrl+Alt there, as Windows makes it, so AltGr layouts type their characters;
/// a left Alt without Ctrl types nothing (Windows sends it as a menu key, `WM_SYSCHAR`); Caps
/// Lock is a toggle; the key itself is down.
#[test]
fn the_key_state_for_tounicodeex() {
    let down = |s: &[u8; 256], v: u16| s[usize::from(v)] & 0x80 != 0;
    let (state, types) = key_state(&[KeyCode::RIGHT_OPTION], false, 0x51);
    assert!(types);
    for v in [vk::CONTROL, vk::LCONTROL, vk::MENU, vk::RMENU, 0x51] {
        assert!(down(&state, v), "{v:#x}");
    }
    assert!(!down(&state, vk::SHIFT));

    let (state, types) = key_state(&[KeyCode::OPTION], false, 0x51);
    assert!(!types, "Alt+Q is a menu key");
    assert!(down(&state, vk::LMENU) && !down(&state, vk::CONTROL));

    let (state, types) = key_state(&[KeyCode::CONTROL, KeyCode::OPTION], false, 0x51);
    assert!(types, "Ctrl+Alt types what AltGr types");
    assert!(down(&state, vk::LCONTROL) && down(&state, vk::LMENU));

    let (state, types) = key_state(&[KeyCode::RIGHT_SHIFT], true, 0x41);
    assert!(types);
    assert!(down(&state, vk::SHIFT) && down(&state, vk::RSHIFT));
    assert_eq!(state[usize::from(vk::CAPITAL)] & 1, 1, "Caps Lock on");
    let (state, _) = key_state(&[], false, 0x41);
    assert_eq!(state[usize::from(vk::CAPITAL)], 0);
    assert_eq!(state.iter().filter(|b| **b != 0).count(), 1, "only the key");
}

/// Caps Lock on Windows: `GetKeyState(VK_CAPITAL) & 1` read at each press. When that reading
/// follows the presses (the thread's key state is kept up to date) it is the state; when it
/// stands still (a background thread's key state can be the one it last read), the tracker
/// toggles its own from the reading it started with.
#[test]
fn caps_lock_follows_the_os_or_toggles() {
    let mut live = CapsTracker::new(false);
    assert!(!live.on());
    assert!(live.pressed(true));
    assert!(!live.pressed(false));
    assert!(live.pressed(true));
    let mut stale = CapsTracker::new(true);
    assert!(stale.on());
    assert!(!stale.pressed(true));
    assert!(stale.pressed(true));
    assert!(!stale.pressed(true));
}

// MARK: - Linux's reader, the pure parts

/// A device is a keyboard as udev's `ID_INPUT_KEYBOARD` says: it has every key from Escape to
/// D (evdev 1–31: Escape, the number row, Q to ], Return, left Ctrl, A to S). A mouse with a few
/// buttons, a power button or a media remote isn't.
#[test]
fn a_keyboard_is_what_udev_calls_one() {
    assert!(is_keyboard(|code| code < 120));
    assert!(is_keyboard(|code| (1..=31).contains(&code)));
    assert!(!is_keyboard(|code| (2..=31).contains(&code)));
    assert!(!is_keyboard(|code| code == ev::KEY_POWER));
    assert!(!is_keyboard(|code| (113..=115).contains(&code)));
    assert!(!is_keyboard(|_| false));
}

/// What the tray will say about the keyboard (Task 10): readable as soon as one keyboard is
/// open; else denied if a device couldn't be opened (the udev rule isn't installed, or the
/// session isn't active), else no keyboard at all. And the evdev values.
#[test]
fn keyboard_access_states() {
    assert_eq!(access(1, 0), KeyboardAccess::Ok);
    assert_eq!(access(2, 5), KeyboardAccess::Ok);
    assert_eq!(access(0, 3), KeyboardAccess::Denied);
    assert_eq!(access(0, 0), KeyboardAccess::NoDevices);
    assert_eq!(press(0), Some(Press::Up));
    assert_eq!(press(1), Some(Press::Down));
    assert_eq!(press(2), Some(Press::Repeat));
    assert_eq!(press(3), None);
    let m = Message::Access(KeyboardAccess::Denied);
    assert!(matches!(m, Message::Access(KeyboardAccess::Denied)));
}

/// sysfs's key bitmap (hexadecimal words, the highest first) tells a keyboard before it is
/// opened: a laptop keyboard's (64-bit words) and a 32-bit kernel's are; a mouse's, a power
/// button's and an empty one aren't; text that isn't a bitmap says nothing.
#[test]
fn the_sysfs_bitmap_tells_a_keyboard() {
    let keyboard = "402000000 3803078f800d001 feffffdfffefffff fffffffffffffffe";
    assert_eq!(sysfs_keyboard(keyboard, 64), Some(true));
    assert_eq!(sysfs_keyboard("fffffffe", 32), Some(true));
    assert_eq!(sysfs_keyboard("ffff0000 fffffffe", 32), Some(true));
    assert_eq!(sysfs_keyboard("1f0000 0 0 0 0", 64), Some(false), "a mouse");
    assert_eq!(
        sysfs_keyboard("10000000000000 0", 64),
        Some(false),
        "a power button"
    );
    assert_eq!(sysfs_keyboard("0", 64), Some(false));
    assert_eq!(
        sysfs_keyboard("fffffffffffffffc", 64),
        Some(false),
        "no Escape"
    );
    assert_eq!(sysfs_keyboard("", 64), None);
    assert_eq!(sysfs_keyboard("not hex", 64), None);
}

// MARK: - Linux: xkbcommon and the kernel's codes

/// The table's evdev constants are the kernel's (`linux/input-event-codes.h`, through the
/// `evdev` crate).
#[cfg(target_os = "linux")]
#[test]
fn evdev_constants_are_the_kernels() {
    use evdev::KeyCode as K;
    for (ours, kernel) in [
        (ev::KEY_ESC, K::KEY_ESC),
        (ev::KEY_GRAVE, K::KEY_GRAVE),
        (ev::KEY_BACKSLASH, K::KEY_BACKSLASH),
        (ev::KEY_102ND, K::KEY_102ND),
        (ev::KEY_F12, K::KEY_F12),
        (ev::KEY_RO, K::KEY_RO),
        (ev::KEY_KPENTER, K::KEY_KPENTER),
        (ev::KEY_RIGHTCTRL, K::KEY_RIGHTCTRL),
        (ev::KEY_KPSLASH, K::KEY_KPSLASH),
        (ev::KEY_SYSRQ, K::KEY_SYSRQ),
        (ev::KEY_RIGHTALT, K::KEY_RIGHTALT),
        (ev::KEY_HOME, K::KEY_HOME),
        (ev::KEY_UP, K::KEY_UP),
        (ev::KEY_PAGEUP, K::KEY_PAGEUP),
        (ev::KEY_LEFT, K::KEY_LEFT),
        (ev::KEY_RIGHT, K::KEY_RIGHT),
        (ev::KEY_END, K::KEY_END),
        (ev::KEY_DOWN, K::KEY_DOWN),
        (ev::KEY_PAGEDOWN, K::KEY_PAGEDOWN),
        (ev::KEY_INSERT, K::KEY_INSERT),
        (ev::KEY_DELETE, K::KEY_DELETE),
        (ev::KEY_POWER, K::KEY_POWER),
        (ev::KEY_KPEQUAL, K::KEY_KPEQUAL),
        (ev::KEY_PAUSE, K::KEY_PAUSE),
        (ev::KEY_YEN, K::KEY_YEN),
        (ev::KEY_LEFTMETA, K::KEY_LEFTMETA),
        (ev::KEY_RIGHTMETA, K::KEY_RIGHTMETA),
        (ev::KEY_COMPOSE, K::KEY_COMPOSE),
        (ev::KEY_F13, K::KEY_F13),
        (ev::KEY_F19, K::KEY_F19),
    ] {
        assert_eq!(ours, kernel.code(), "{kernel:?}");
    }
}

/// xkbcommon types each layout's text, AltGr's too: German AltGr+Q "@", Polish AltGr+L "ł",
/// Ukrainian letters; the US right Alt is an Alt, and Alt+key types nothing (a shortcut); Shift
/// and Caps Lock (its lock set from the keyboard's light too) give capitals; Ctrl+letter is a
/// control character, so no text.
#[cfg(target_os = "linux")]
#[test]
fn xkbcommon_types_each_layouts_text() {
    use catav_desktop::keys::linux::XkbTranslator;

    fn typed(layout: &str, keys: &[(u16, Press)]) -> Vec<String> {
        let t = XkbTranslator::from_names(layout, "").expect("xkb-data installed");
        let mut kb = Keyboard::new(t, PhysicalLayout::PcIso);
        let mut out = vec![];
        for (i, (code, press)) in keys.iter().enumerate() {
            if let Some(e) = kb.key(*code, *press, i as f64)
                && e.kind == KeyEventKind::Down
            {
                out.push(e.characters);
            }
        }
        out
    }
    let tap = |code: u16| [(code, Press::Down), (code, Press::Up)];
    let with = |m: u16, code: u16| {
        [
            (m, Press::Down),
            (code, Press::Down),
            (code, Press::Up),
            (m, Press::Up),
        ]
    };
    assert_eq!(typed("de", &with(ev::KEY_RIGHTALT, ev::KEY_Q)), ["@"]);
    assert_eq!(typed("de", &tap(ev::KEY_Y)), ["z"]);
    assert_eq!(typed("pl", &with(ev::KEY_RIGHTALT, ev::KEY_L)), ["ł"]);
    assert_eq!(typed("ua", &tap(ev::KEY_A)), ["ф"]);
    assert_eq!(typed("us", &with(ev::KEY_LEFTSHIFT, ev::KEY_A)), ["A"]);
    assert_eq!(typed("us", &with(ev::KEY_RIGHTALT, ev::KEY_Q)), [""]);
    assert_eq!(typed("us", &with(ev::KEY_LEFTALT, ev::KEY_Q)), [""]);
    assert_eq!(typed("us", &with(ev::KEY_LEFTCTRL, ev::KEY_C)), [""]);
    let mut caps = tap(ev::KEY_CAPSLOCK).to_vec();
    caps.extend(tap(ev::KEY_A));
    assert_eq!(typed("us", &caps), ["A"]);

    // The lock lights a keyboard showed when it was opened.
    let mut t = XkbTranslator::from_names("us", "").unwrap();
    t.set_locks(true, false);
    assert!(t.caps_lock());
    let mut kb = Keyboard::new(t, PhysicalLayout::PcAnsi);
    let e = kb.key(ev::KEY_A, Press::Down, 0.0).unwrap();
    assert_eq!(
        (e.characters.as_str(), e.modifiers),
        ("A", ModifierSet::CAPS_LOCK)
    );
}

/// While the password gate is shut xkbcommon isn't asked for text, but its state is still fed:
/// Shift pressed in a field, or Caps Lock, still apply to the first key after it.
#[cfg(target_os = "linux")]
#[test]
fn xkbcommon_keeps_its_state_while_gated() {
    use catav_desktop::keys::linux::XkbTranslator;
    let t = XkbTranslator::from_names("us", "").expect("xkb-data installed");
    let mut kb = Keyboard::new(t, PhysicalLayout::PcAnsi);
    kb.set_gated(true);
    kb.key(ev::KEY_LEFTSHIFT, Press::Down, 0.0);
    let e = kb.key(ev::KEY_A, Press::Down, 0.1).unwrap();
    assert_eq!(e.characters, "", "no text in a field");
    kb.key(ev::KEY_A, Press::Up, 0.2);
    kb.set_gated(false);
    let e = kb.key(ev::KEY_B, Press::Down, 0.3).unwrap();
    assert_eq!(e.characters, "B", "Shift from the field still held");
    kb.key(ev::KEY_B, Press::Up, 0.4);
    kb.key(ev::KEY_LEFTSHIFT, Press::Up, 0.5);
    kb.set_gated(true);
    kb.key(ev::KEY_CAPSLOCK, Press::Down, 0.6);
    kb.key(ev::KEY_CAPSLOCK, Press::Up, 0.7);
    kb.set_gated(false);
    let e = kb.key(ev::KEY_C, Press::Down, 0.8).unwrap();
    assert_eq!(e.characters, "C", "Caps Lock pressed in a field is on");
}

/// With an X server (Xvfb in Docker and CI), the keymap is the server's.
#[cfg(target_os = "linux")]
#[test]
fn xkbcommon_reads_the_x_servers_keymap() {
    use catav_desktop::keys::linux::XkbTranslator;
    if std::env::var_os("DISPLAY").is_none() {
        eprintln!("no DISPLAY: the X server's keymap is checked under Xvfb");
        return;
    }
    let t = XkbTranslator::new();
    assert_eq!(t.source(), "the X server");
    let mut kb = Keyboard::new(t, PhysicalLayout::PcAnsi);
    let e = kb.key(ev::KEY_A, Press::Down, 0.0).unwrap();
    assert!(!e.characters.is_empty());
}

/// The uinput tests make keyboards every reader sees: one at a time.
#[cfg(target_os = "linux")]
static UINPUT: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The reader finds a keyboard plugged in while it runs (inotify: at once), sends its lights,
/// then its keys in order (evdev code and value), and when it is unplugged with a key held, that
/// key's release and that no keyboard is left. Runs where `/dev/uinput` can make a keyboard
/// (Docker: `--privileged -v /dev:/dev`); elsewhere it says so and passes.
#[cfg(target_os = "linux")]
#[test]
fn the_reader_reads_a_keyboard_plugged_in() {
    let _one_at_a_time = UINPUT.lock().unwrap_or_else(|e| e.into_inner());
    use catav_desktop::keys::linux::{INPUT_DIR, RESCAN, spawn_reader};
    use evdev::uinput::VirtualDevice;
    use evdev::{AttributeSet, EventType, InputEvent, KeyCode as K};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    if std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/uinput")
        .is_err()
    {
        eprintln!("no writable /dev/uinput: the reader is checked in Docker with uinput");
        return;
    }
    let (tx, rx) = mpsc::channel();
    spawn_reader(INPUT_DIR.into(), move |m| tx.send(m).is_ok()).unwrap();
    // Until `want`, within a scan and a bit; the messages on the way.
    let until = |want: &dyn Fn(&Message) -> bool| -> Vec<Message> {
        let end = Instant::now() + RESCAN + Duration::from_secs(3);
        let mut seen = vec![];
        while let Ok(m) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            seen.push(m);
            if want(&m) {
                return seen;
            }
        }
        panic!("not within a scan ({} messages)", seen.len());
    };
    let first = until(&|m| matches!(m, Message::Access(_)));
    let before = *first.last().unwrap();

    let keys: AttributeSet<K> = (1..=88u16).map(K::new).collect();
    let mut keyboard = VirtualDevice::builder()
        .unwrap()
        .name("catav test keyboard")
        .with_keys(&keys)
        .unwrap()
        .build()
        .unwrap();
    if before != Message::Access(KeyboardAccess::Ok) {
        let seen = until(&|m| *m == Message::Access(KeyboardAccess::Ok));
        assert!(seen.iter().any(|m| matches!(m, Message::Locks { .. })));
    } else {
        // Another keyboard is open already: give the scan its time to open this one too.
        std::thread::sleep(RESCAN + Duration::from_millis(500));
    }

    let ours = [ev::KEY_A, ev::KEY_102ND, ev::KEY_LEFTSHIFT];
    let key = |code: u16, value: i32| InputEvent::new(EventType::KEY.0, code, value);
    for (code, value) in [
        (ev::KEY_A, 1),
        (ev::KEY_A, 0),
        (ev::KEY_102ND, 1),
        (ev::KEY_102ND, 0),
        (ev::KEY_LEFTSHIFT, 1),
    ] {
        keyboard.emit(&[key(code, value)]).unwrap();
    }
    let mut got = vec![];
    while got.len() < 5 {
        let seen = until(&|m| matches!(m, Message::Key { .. }));
        if let Some(Message::Key { code, value }) = seen.last()
            && ours.contains(code)
        {
            got.push((*code, *value));
        }
    }
    assert!(
        got == [
            (ev::KEY_A, 1),
            (ev::KEY_A, 0),
            (ev::KEY_102ND, 1),
            (ev::KEY_102ND, 0),
            (ev::KEY_LEFTSHIFT, 1)
        ],
        "the keys, in order"
    );

    drop(keyboard);
    let seen = until(&|m| {
        *m == Message::Key {
            code: ev::KEY_LEFTSHIFT,
            value: 0,
        }
    });
    assert!(!seen.is_empty());
    if before != Message::Access(KeyboardAccess::Ok) {
        until(&|m| *m == before);
    }
}

/// A keyboard the reader may no longer read (another session became the active one: logind
/// took the ACL back) is closed unread: the batch that comes after is dropped, its keys down are
/// let go, and the reader says a keyboard exists that it can't read. The access check stands in
/// for logind's ACL (root reads anything); a permission change on the node (inotify's
/// `IN_ATTRIB`, as an ACL change makes) has the reader look again: readable, the keyboard is
/// opened again; not readable, it is closed at once, with no key needed. Runs where
/// `/dev/uinput` can make a keyboard (Docker: `--privileged -v /dev:/dev`).
#[cfg(target_os = "linux")]
#[test]
fn the_reader_stops_reading_a_keyboard_it_may_no_longer_read() {
    let _one_at_a_time = UINPUT.lock().unwrap_or_else(|e| e.into_inner());
    use catav_desktop::keys::linux::{INPUT_DIR, RESCAN, spawn_reader_with};
    use evdev::uinput::VirtualDevice;
    use evdev::{AttributeSet, EventType, InputEvent, KeyCode as K};
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    if std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/uinput")
        .is_err()
    {
        eprintln!("no writable /dev/uinput: the reader is checked in Docker with uinput");
        return;
    }
    let allowed = Arc::new(AtomicBool::new(true));
    let (tx, rx) = mpsc::channel();
    let check = allowed.clone();
    spawn_reader_with(
        INPUT_DIR.into(),
        move |_| check.load(Ordering::SeqCst),
        move |m| tx.send(m).is_ok(),
    )
    .unwrap();
    let until = |want: &dyn Fn(&Message) -> bool| -> Vec<Message> {
        let end = Instant::now() + RESCAN + Duration::from_secs(3);
        let mut seen = vec![];
        while let Ok(m) = rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
            seen.push(m);
            if want(&m) {
                return seen;
            }
        }
        panic!("not in time ({} messages)", seen.len());
    };
    let first = until(&|m| matches!(m, Message::Access(_)));
    if *first.last().unwrap() == Message::Access(KeyboardAccess::Ok) {
        eprintln!("another keyboard is readable here: the test needs a machine without one");
        return;
    }

    let keys: AttributeSet<K> = (1..=88u16).map(K::new).collect();
    let mut keyboard = VirtualDevice::builder()
        .unwrap()
        .name("catav revoke test keyboard")
        .with_keys(&keys)
        .unwrap()
        .build()
        .unwrap();
    let node = keyboard
        .enumerate_dev_nodes_blocking()
        .unwrap()
        .flatten()
        .next()
        .unwrap();
    let touch = || {
        // A permission change, as logind's ACL change is: inotify's IN_ATTRIB.
        let mode = std::fs::metadata(&node).unwrap().permissions().mode();
        std::fs::set_permissions(&node, std::fs::Permissions::from_mode(mode ^ 0o004)).unwrap();
        std::fs::set_permissions(&node, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let key = |code: u16, value: i32| InputEvent::new(EventType::KEY.0, code, value);
    until(&|m| *m == Message::Access(KeyboardAccess::Ok));

    // Shift held; then the access goes, and the next key comes: dropped unread, Shift let go.
    keyboard.emit(&[key(ev::KEY_LEFTSHIFT, 1)]).unwrap();
    until(&|m| {
        *m == Message::Key {
            code: ev::KEY_LEFTSHIFT,
            value: 1,
        }
    });
    allowed.store(false, Ordering::SeqCst);
    keyboard.emit(&[key(ev::KEY_A, 1)]).unwrap();
    let seen = until(&|m| *m == Message::Access(KeyboardAccess::Denied));
    assert!(seen.contains(&Message::Key {
        code: ev::KEY_LEFTSHIFT,
        value: 0
    }));
    assert!(
        !seen
            .iter()
            .any(|m| matches!(m, Message::Key { code, .. } if *code == ev::KEY_A)),
        "the key after the access went is never read"
    );

    // The access is back (the session is the active one again): opened again, read again.
    allowed.store(true, Ordering::SeqCst);
    touch();
    until(&|m| *m == Message::Access(KeyboardAccess::Ok));
    // (The kernel still has A and Shift down: they come up first, as a press of a key down
    // would be ignored.)
    for (code, value) in [
        (ev::KEY_A, 0),
        (ev::KEY_LEFTSHIFT, 0),
        (ev::KEY_LEFTSHIFT, 1),
    ] {
        keyboard.emit(&[key(code, value)]).unwrap();
    }
    until(&|m| {
        *m == Message::Key {
            code: ev::KEY_LEFTSHIFT,
            value: 1,
        }
    });

    // The access goes with no key after it: the permission change alone closes the keyboard.
    allowed.store(false, Ordering::SeqCst);
    touch();
    let seen = until(&|m| *m == Message::Access(KeyboardAccess::Denied));
    assert!(seen.contains(&Message::Key {
        code: ev::KEY_LEFTSHIFT,
        value: 0
    }));
    drop(keyboard);
    until(&|m| *m == Message::Access(KeyboardAccess::NoDevices));
}
