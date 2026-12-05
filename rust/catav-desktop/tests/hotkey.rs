//! The hide shortcut in the key flow (`catav_desktop::flow`; Linux's matching, which Windows
//! replaces with `RegisterHotKey`) and the pure side of Windows' registration (`hotkey`).
//!
//! Review Focus 4: the shortcut pressed in a password field or at the lock screen hides or shows
//! the cat, and no key of it reaches the brain, the statistics or the pop-ups. It is matched on
//! key codes, once for a held chord, and a recorder takes only keys that passed the gate.

use catav_core::behavior::settings_storage::MemoryStorage;
use catav_core::input::key_event::ModifierSet;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_core::stats::LocalDay;
use catav_desktop::flow::{Flowed, KeyFlow};
use catav_desktop::hotkey::Shortcuts;
use catav_desktop::keys::table::{self, evdev_codes as ev};
use catav_desktop::keys::{Keyboard, Press, Translator};
use catav_desktop::secure::{Detection, FocusMessage, KeyRoute};
use catav_shell::app::Desktop;
use catav_shell::driver::{CatDriver, Pointer};
use catav_shell::prefs::AppPrefs;
use catav_shell::shortcut::{Recorded, Shortcut, record};

const DAY: LocalDay = LocalDay {
    year: 2026,
    month: 12,
    day: 4,
};

fn day() -> LocalDay {
    DAY
}

const FPS: f64 = 30.0;

/// A Linux-like translator: evdev codes through the table, a letter's text for the keys the
/// tests type.
#[derive(Default)]
struct Evdev;

impl Translator for Evdev {
    type Key = u16;

    fn code(&self, key: u16, layout: PhysicalLayout) -> Option<KeyCode> {
        table::from_evdev(key, layout)
    }

    fn is_iso_key(&self, key: u16) -> bool {
        key == ev::KEY_102ND
    }

    fn translate(&mut self, key: u16, press: Press, _: &[KeyCode], asked: bool) -> String {
        match (press, asked, key) {
            (Press::Up, _, _) | (_, false, _) => String::new(),
            (_, true, ev::KEY_C) => "c".into(),
            (_, true, ev::KEY_H) => "h".into(),
            _ => String::new(),
        }
    }

    fn caps_lock(&self) -> bool {
        false
    }
}

const LEFT_CTRL: u16 = ev::KEY_LEFTCTRL;
const LEFT_ALT: u16 = ev::KEY_LEFTALT;
const LEFT_SUPER: u16 = ev::KEY_LEFTMETA;

/// The app's loop around the key flow and one cat (pop-ups on, to show that nothing pops).
struct App {
    flow: KeyFlow<Evdev>,
    cat: CatDriver,
    t: f64,
}

impl App {
    fn new(shortcut: Option<Shortcut>) -> App {
        let desktop = Desktop::new();
        let prefs = AppPrefs {
            show_key_popups: true,
            ..AppPrefs::desktop()
        };
        let modules = desktop.load_settings(&MemoryStorage::new());
        let mut cat = desktop.driver(&prefs, modules, PhysicalLayout::PcAnsi, 7, None);
        assert!(cat.set_width(prefs.size.width(), 1.0));
        cat.step(0.0, Pointer::Untracked);
        let keyboard = Keyboard::new(Evdev, PhysicalLayout::PcAnsi);
        let route = KeyRoute::new(desktop.stats(), PhysicalLayout::PcAnsi);
        let mut flow = KeyFlow::new(keyboard, route);
        flow.set_shortcut(shortcut);
        App { flow, cat, t: 0.0 }
    }

    fn frames_until(&mut self, to: f64) {
        while self.t + 1.0 / FPS <= to + 1e-9 {
            self.t += 1.0 / FPS;
            self.cat.step(self.t, Pointer::Untracked);
        }
    }

    fn key(&mut self, key: u16, press: Press, t: f64) -> Flowed {
        self.frames_until(t);
        self.flow.key(key, press, t, &mut self.cat, day)
    }

    /// The chord's modifiers down, one by one, then `key`: each key's result, the last the
    /// key's.
    fn chord(&mut self, mods: &[u16], key: u16, t: f64) -> Flowed {
        for (i, m) in mods.iter().enumerate() {
            let flowed = self.key(*m, Press::Down, t + 0.01 * i as f64);
            assert!(!flowed.hotkey, "a modifier alone is no shortcut");
        }
        self.key(key, Press::Down, t + 0.1)
    }

    /// Everything let go.
    fn release(&mut self, mods: &[u16], key: u16, t: f64) {
        self.key(key, Press::Up, t);
        for m in mods {
            self.key(*m, Press::Up, t + 0.01);
        }
    }

    fn focus(&mut self, m: FocusMessage, t: f64) {
        self.frames_until(t);
        self.flow.focus_message(m, &mut (), t, &mut self.cat, day);
    }

    fn lock(&mut self, on: bool, t: f64) {
        self.frames_until(t);
        self.flow.lock_message(on, &mut (), t, &mut self.cat, day);
    }

    fn keys_today(&self) -> i64 {
        self.flow.route().stats().report(DAY).unwrap().today.keys
    }

    fn last_key_at(&self) -> f64 {
        self.cat.session().cat().brain.facts().last_key_at
    }
}

const CHORD: [u16; 3] = [LEFT_CTRL, LEFT_ALT, LEFT_SUPER];

/// Review Focus 4. The shortcut is pressed (a) with nothing wrong, (b) in a password field and
/// (c) at the lock screen: each time it says to toggle the cat, once. In the field and at the
/// lock screen none of its keys reaches the statistics, the brain or the pop-ups, as in phase
/// 4a's `password_focus_drops_keys_and_covers_eyes`; outside them its key goes on to all three
/// unchanged.
fn behind_the_gate(shortcut: Shortcut, mods: &[u16], key: u16, popup: Option<&str>) {
    let mut app = App::new(Some(shortcut));
    app.focus(FocusMessage::Detection(Detection::Watching), 0.1);

    // Open gate: the toggle, and the C key reached the statistics and the cat as ever.
    let flowed = app.chord(mods, key, 1.0);
    assert!(flowed.hotkey);
    assert_eq!(flowed.reached, 1, "the key itself goes through the gate");
    app.frames_until(1.3);
    assert_eq!(app.keys_today(), 1);
    assert_eq!(app.last_key_at(), 1.1);
    if let Some(text) = popup {
        assert!(app.cat.session().popups().iter().any(|p| p.text == text));
    }
    // A held chord toggles once: its auto-repeats (evdev value 2) are not presses.
    let held = app.key(key, Press::Repeat, 1.2);
    assert!(!held.hotkey && held.reached == 1);
    app.release(mods, key, 1.4);

    // A password field has the focus.
    app.focus(FocusMessage::PasswordFocused(true), 2.0);
    let (keys, last, popups) = (
        app.keys_today(),
        app.last_key_at(),
        app.cat.session().popups().len(),
    );
    let flowed = app.chord(mods, key, 3.0);
    assert!(flowed.hotkey, "works in a password field");
    assert_eq!(flowed.reached, 0, "its keys stay out");
    assert!(!app.key(key, Press::Repeat, 3.2).hotkey);
    app.release(mods, key, 3.4);
    // Again: each press is one toggle.
    assert!(app.chord(mods, key, 3.6).hotkey);
    app.release(mods, key, 3.8);
    app.frames_until(4.5);
    assert_eq!(app.keys_today(), keys);
    assert_eq!(app.last_key_at(), last, "the brain saw no key");
    assert_eq!(app.cat.session().popups().len(), popups);
    assert!(app.cat.session().popups().iter().all(|p| p.at < 2.0));
    assert_eq!(app.cat.renderer().cat().popup_count(), popups);
    assert!(app.cat.renderer().cat().down_keys().is_empty());
    app.focus(FocusMessage::PasswordFocused(false), 5.0);

    // The session is locked.
    app.lock(true, 6.0);
    let flowed = app.chord(mods, key, 7.0);
    assert!(flowed.hotkey, "works at the lock screen");
    assert_eq!(flowed.reached, 0);
    app.release(mods, key, 7.4);
    app.frames_until(8.0);
    assert_eq!(app.keys_today(), keys);
    assert_eq!(app.last_key_at(), last);
    assert_eq!(app.cat.session().popups().len(), popups);
    app.lock(false, 9.0);
}

#[test]
fn the_hide_shortcut_works_behind_the_gate() {
    // The default, Ctrl+Alt+Win+C (a chord with Ctrl or Win pops nothing up, as on the Mac).
    behind_the_gate(Shortcut::DEFAULT, &CHORD, ev::KEY_C, None);
    // Alt+H: the key's own pop-up shows outside the gate, never inside it.
    let alt_h = Shortcut {
        modifiers: ModifierSet::OPTION,
        code: KeyCode::H,
    };
    behind_the_gate(alt_h, &[LEFT_ALT], ev::KEY_H, Some("h"));
}

/// Only the chord: a different modifier set or key says nothing, and with no shortcut set nothing
/// matches; the shortcut is the person's to change.
#[test]
fn only_the_chord_toggles() {
    let mut app = App::new(Some(Shortcut::DEFAULT));
    assert!(!app.chord(&[LEFT_CTRL, LEFT_ALT], ev::KEY_C, 1.0).hotkey);
    app.release(&[LEFT_CTRL, LEFT_ALT], ev::KEY_C, 1.5);
    assert!(!app.chord(&CHORD, ev::KEY_H, 2.0).hotkey);
    app.release(&CHORD, ev::KEY_H, 2.5);
    assert!(
        !app.chord(
            &[LEFT_CTRL, LEFT_ALT, LEFT_SUPER, ev::KEY_LEFTSHIFT],
            ev::KEY_C,
            3.0
        )
        .hotkey
    );
    app.release(
        &[LEFT_CTRL, LEFT_ALT, LEFT_SUPER, ev::KEY_LEFTSHIFT],
        ev::KEY_C,
        3.5,
    );
    assert!(app.chord(&CHORD, ev::KEY_C, 4.0).hotkey);
    app.release(&CHORD, ev::KEY_C, 4.5);
    // Changed to Ctrl+Alt+H, then cleared.
    app.flow.set_shortcut(Some(Shortcut {
        modifiers: ModifierSet::CONTROL | ModifierSet::OPTION,
        code: KeyCode::H,
    }));
    assert!(!app.chord(&CHORD, ev::KEY_C, 5.0).hotkey);
    app.release(&CHORD, ev::KEY_C, 5.5);
    assert!(app.chord(&[LEFT_CTRL, LEFT_ALT], ev::KEY_H, 6.0).hotkey);
    app.release(&[LEFT_CTRL, LEFT_ALT], ev::KEY_H, 6.5);
    app.flow.set_shortcut(None);
    assert!(!app.chord(&[LEFT_CTRL, LEFT_ALT], ev::KEY_H, 7.0).hotkey);
}

/// While recording the next valid chord is taken from the keys that reached the cat; the
/// shortcut isn't matched meanwhile; and a key typed in a password field is never offered.
#[test]
fn recording_takes_the_next_valid_chord() {
    let mut app = App::new(Some(Shortcut::DEFAULT));
    app.flow.set_recording(true);
    // Plain H: a chord the recorder calls invalid; recording goes on.
    let flowed = app.key(ev::KEY_H, Press::Down, 1.0);
    let (held, code) = flowed.chord.expect("a key that reached the cat");
    assert_eq!(record(held, code), Recorded::Invalid);
    app.key(ev::KEY_H, Press::Up, 1.1);
    // The default chord is taken as a chord, not toggled.
    let flowed = app.chord(&CHORD, ev::KEY_C, 2.0);
    assert!(!flowed.hotkey, "the old shortcut is off while recording");
    let (held, code) = flowed.chord.unwrap();
    assert_eq!(record(held, code), Recorded::Taken(Shortcut::DEFAULT));
    assert!(app.key(ev::KEY_C, Press::Repeat, 2.2).chord.is_none());
    app.release(&CHORD, ev::KEY_C, 2.4);
    // Modifiers alone offer nothing.
    assert!(app.key(LEFT_CTRL, Press::Down, 3.0).chord.is_none());
    app.key(LEFT_CTRL, Press::Up, 3.1);

    // Behind the gate nothing is offered: a password's keys are never a shortcut.
    app.focus(FocusMessage::Detection(Detection::Watching), 4.0);
    app.focus(FocusMessage::PasswordFocused(true), 4.1);
    let flowed = app.chord(&[LEFT_CTRL, LEFT_ALT], ev::KEY_H, 5.0);
    assert!(flowed.chord.is_none() && !flowed.hotkey);
    app.release(&[LEFT_CTRL, LEFT_ALT], ev::KEY_H, 5.4);
    app.focus(FocusMessage::PasswordFocused(false), 6.0);

    // Done: the shortcut works again.
    app.flow.set_recording(false);
    assert!(app.chord(&CHORD, ev::KEY_C, 8.0).hotkey);
}

/// Esc, bare, is what the recorder cancels with.
#[test]
fn escape_cancels_recording() {
    let mut app = App::new(Some(Shortcut::DEFAULT));
    app.flow.set_recording(true);
    let flowed = app.key(ev::KEY_ESC, Press::Down, 1.0);
    let (held, code) = flowed.chord.unwrap();
    assert_eq!(
        record(held, code),
        catav_shell::shortcut::Recorded::Cancelled
    );
}

/// Recording ends whenever Settings goes or loses the focus, and only then; while it lasts the
/// saved shortcut is off.
#[test]
fn recording_ends_when_settings_goes_or_blurs() {
    let mut shortcuts = Shortcuts::default();
    // Not recording: nothing to end, the saved shortcut stands.
    for (open, lost) in [(true, false), (false, false), (true, true), (false, true)] {
        assert!(!shortcuts.must_stop(open, lost));
    }
    assert_eq!(
        shortcuts.active(Some(Shortcut::DEFAULT)),
        Some(Shortcut::DEFAULT)
    );
    shortcuts.set_recording(true);
    assert_eq!(shortcuts.active(Some(Shortcut::DEFAULT)), None);
    assert!(
        !shortcuts.must_stop(true, false),
        "Settings is up and focused"
    );
    assert!(shortcuts.must_stop(false, false), "Settings closed");
    assert!(shortcuts.must_stop(true, true), "Settings lost the focus");
    assert!(shortcuts.must_stop(false, true));
}

/// After recording ended that way (as the app wires it: the recorder, the flow and the saved
/// shortcut put back), a chord typed anywhere changes nothing, and the saved shortcut works again.
#[test]
fn a_chord_after_recording_ended_changes_nothing() {
    let mut app = App::new(Some(Shortcut::DEFAULT));
    let mut shortcuts = Shortcuts::default();
    shortcuts.set_recording(true);
    app.flow.set_recording(true);
    app.flow
        .set_shortcut(shortcuts.active(Some(Shortcut::DEFAULT)));
    assert!(
        !app.chord(&CHORD, ev::KEY_C, 1.0).hotkey,
        "off while recording"
    );
    app.release(&CHORD, ev::KEY_C, 1.4);

    // Settings closes.
    assert!(shortcuts.must_stop(false, false));
    shortcuts.set_recording(false);
    app.flow.set_recording(false);
    app.flow
        .set_shortcut(shortcuts.active(Some(Shortcut::DEFAULT)));

    // Ctrl+S typed in another app: no chord is offered, nothing is taken.
    let flowed = app.chord(&[LEFT_CTRL], ev::KEY_S, 2.0);
    assert!(flowed.chord.is_none() && !flowed.hotkey);
    assert_eq!(shortcuts.chord(ModifierSet::CONTROL, KeyCode::S), None);
    app.release(&[LEFT_CTRL], ev::KEY_S, 2.4);
    // The saved shortcut is back.
    assert!(app.chord(&CHORD, ev::KEY_C, 3.0).hotkey);
}

#[cfg(test)]
mod windows_flags {
    use catav_core::input::key_event::ModifierSet;
    use catav_desktop::hotkey::{
        MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, mod_flags,
    };

    /// `RegisterHotKey`'s modifier flags for a chord: Alt, Ctrl, Shift, Win; and a held chord
    /// doesn't repeat (R9).
    #[test]
    fn the_chord_becomes_registerhotkey_flags() {
        let all =
            ModifierSet::CONTROL | ModifierSet::OPTION | ModifierSet::COMMAND | ModifierSet::SHIFT;
        assert_eq!(
            mod_flags(all),
            MOD_ALT | MOD_CONTROL | MOD_SHIFT | MOD_WIN | MOD_NOREPEAT
        );
        assert_eq!(
            mod_flags(ModifierSet::CONTROL | ModifierSet::OPTION | ModifierSet::COMMAND),
            0x1 | 0x2 | 0x8 | 0x4000
        );
        assert_eq!(mod_flags(ModifierSet::OPTION), MOD_ALT | MOD_NOREPEAT);
        // Caps Lock isn't part of a chord.
        assert_eq!(mod_flags(ModifierSet::CAPS_LOCK), MOD_NOREPEAT);
    }
}

#[cfg(windows)]
mod windows_registration {
    use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
    use catav_desktop::hotkey::{Hotkey, Registered};
    use catav_shell::shortcut::Shortcut;
    use std::cell::Cell;
    use std::rc::Rc;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_HOTKEY};

    /// The chord is registered; another window can't have it at the same time (R10: it is told
    /// so); WM_HOTKEY at the window calls the app's callback; clearing lets the chord go.
    #[test]
    fn registering_the_chord_and_hearing_it() {
        let heard = Rc::new(Cell::new(0));
        let counter = heard.clone();
        let mut first = Hotkey::new(move || counter.set(counter.get() + 1)).unwrap();
        let mut second = Hotkey::new(|| {}).unwrap();
        let shape = PhysicalLayout::PcAnsi;
        assert_eq!(
            first.set(Some(Shortcut::DEFAULT), shape),
            Registered::Active
        );
        assert_eq!(
            second.set(Some(Shortcut::DEFAULT), shape),
            Registered::Failed
        );
        // SAFETY: our own window, on this thread: the procedure runs now.
        unsafe { SendMessageW(first.hwnd(), WM_HOTKEY, Some(WPARAM(1)), Some(LPARAM(0))) };
        assert_eq!(heard.get(), 1);
        unsafe { SendMessageW(second.hwnd(), WM_HOTKEY, Some(WPARAM(1)), Some(LPARAM(0))) };
        assert_eq!(heard.get(), 1, "each window calls its own");
        assert_eq!(first.set(None, shape), Registered::Off);
        assert_eq!(
            second.set(Some(Shortcut::DEFAULT), shape),
            Registered::Active
        );
    }
}
