//! The key flow (`catav_desktop::flow`), the app's own: the OS's keys and the password and lock
//! watchers' messages, in the order the loop gets them, through the keyboard and the password
//! gate to the statistics and the cat. The OS is faked (its translator, Windows' Raw Input queue
//! and its queries); the cat is the desktop's, with pop-ups on (to show that nothing pops).
//!
//! - Windows: a password field's last keys, still queued when UI Automation's "focus left"
//!   arrives (Windows hands the loop posted messages before pending input), stay out.
//! - Windows: the keys before a session lock, in the same queue, reach the cat before the lock
//!   shuts the gate.
//! - While the gate is shut no key's text is made: the translator isn't asked for it (it still
//!   sees every key, so its modifiers and locks stay right).

use catav_core::behavior::settings_storage::MemoryStorage;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_core::stats::LocalDay;
use catav_desktop::flow::{Flowed, KeyFlow, KeyQueue, RawQueue, WinOs};
use catav_desktop::keys::table::{self, ISO_SCANCODE, evdev_codes as ev};
use catav_desktop::keys::windows::{Input, RI_KEY_BREAK, RawKeyboard, WinKey};
use catav_desktop::keys::{Keyboard, Press, Translator};
use catav_desktop::secure::{Detection, EXIT_HOLD, FocusMessage, KeyRoute};
use catav_shell::app::Desktop;
use catav_shell::driver::{CatDriver, Pointer};
use catav_shell::prefs::AppPrefs;

const DAY: LocalDay = LocalDay {
    year: 2026,
    month: 12,
    day: 4,
};

fn day() -> LocalDay {
    DAY
}

/// The frames' rate in these tests.
const FPS: f64 = 30.0;

/// The text a fake OS types for a key: its letter or digit (capital with Shift), Tab's tab.
fn text(code: Option<KeyCode>, held: &[KeyCode]) -> String {
    let shift = held.contains(&KeyCode::LEFT_SHIFT) || held.contains(&KeyCode::RIGHT_SHIFT);
    let c = match code {
        Some(KeyCode::A) => "a",
        Some(KeyCode::D) => "d",
        Some(KeyCode::H) => "h",
        Some(KeyCode::J) => "j",
        Some(KeyCode::K) => "k",
        Some(KeyCode::P) => "p",
        Some(KeyCode::W) => "w",
        Some(KeyCode::TWO) => "2",
        Some(KeyCode::TAB) => "\t",
        _ => "",
    };
    if shift {
        c.to_uppercase()
    } else {
        c.to_string()
    }
}

/// One call to a fake translator: the key's code, the press, the modifier keys held, and
/// whether its text was asked for.
type Call = (Option<KeyCode>, Press, Vec<KeyCode>, bool);

/// A Windows-like translator: set-1 scan codes through the table, every call recorded.
#[derive(Default)]
struct Win {
    calls: Vec<Call>,
}

impl Translator for Win {
    type Key = WinKey;

    fn code(&self, key: WinKey, layout: PhysicalLayout) -> Option<KeyCode> {
        table::from_scancode(key.scancode, key.extended, layout)
    }

    fn is_iso_key(&self, key: WinKey) -> bool {
        key.scancode == ISO_SCANCODE && !key.extended
    }

    fn translate(&mut self, key: WinKey, press: Press, held: &[KeyCode], asked: bool) -> String {
        let code = table::from_scancode(key.scancode, key.extended, PhysicalLayout::PcAnsi);
        self.calls.push((code, press, held.to_vec(), asked));
        if press == Press::Up {
            return String::new();
        }
        // Answers whether asked or not: the test reads the calls.
        text(code, held)
    }

    fn caps_lock(&self) -> bool {
        false
    }
}

/// A Linux-like translator: evdev codes through the table, every call recorded.
#[derive(Default)]
struct Evdev {
    calls: Vec<Call>,
}

impl Translator for Evdev {
    type Key = u16;

    fn code(&self, key: u16, layout: PhysicalLayout) -> Option<KeyCode> {
        table::from_evdev(key, layout)
    }

    fn is_iso_key(&self, key: u16) -> bool {
        key == ev::KEY_102ND
    }

    fn translate(&mut self, key: u16, press: Press, held: &[KeyCode], asked: bool) -> String {
        let code = table::from_evdev(key, PhysicalLayout::PcAnsi);
        self.calls.push((code, press, held.to_vec(), asked));
        if press == Press::Up {
            return String::new();
        }
        text(code, held)
    }

    fn caps_lock(&self) -> bool {
        false
    }
}

/// Windows as a turn sees it: what the window procedure queued, a Win32 password edit with the
/// focus or not, and keys the OS can't tell about (none is let go as lost).
#[derive(Default)]
struct FakeOs {
    queued: Vec<Input>,
    password_edit: bool,
}

impl WinOs for FakeOs {
    fn take_input(&mut self) -> Vec<Input> {
        std::mem::take(&mut self.queued)
    }

    fn layout_has_altgr(&mut self) -> bool {
        false
    }

    fn focused_password_edit(&mut self) -> bool {
        self.password_edit
    }

    fn physically_down(&mut self, _: KeyCode, _: WinKey) -> Option<bool> {
        None
    }
}

/// A key's records as the window procedure queues them (set-1 scan code, virtual key): down,
/// then up 40 ms later, at `ms`.
fn tap(scancode: u16, vkey: u16, ms: u32) -> [Input; 2] {
    let record = |flags, time| {
        Input::Record(RawKeyboard {
            make_code: scancode,
            flags,
            vkey,
            time,
        })
    };
    [record(0, ms), record(RI_KEY_BREAK, ms + 40)]
}

const P: (u16, u16) = (0x19, 0x50);
const W: (u16, u16) = (0x11, 0x57);
const D: (u16, u16) = (0x20, 0x44);
const J: (u16, u16) = (0x24, 0x4A);
const K: (u16, u16) = (0x25, 0x4B);
const TWO: (u16, u16) = (0x03, 0x32);
const TAB: (u16, u16) = (0x0F, 0x09);

/// The app's loop around the key flow and one cat: frames at 30 fps, the keys and the watchers'
/// messages between them, as `app/mod.rs` hands them on.
struct App<T: Translator, Q: KeyQueue<T>> {
    flow: KeyFlow<T>,
    queue: Q,
    cat: CatDriver,
    /// The last frame's time.
    t: f64,
    /// Each frame's keys drawn down, and whether the eyes were covered.
    frames: Vec<(f64, Vec<KeyCode>, bool)>,
}

/// The desktop's cat, with pop-ups on, and its route.
fn cat_and_route() -> (CatDriver, KeyRoute) {
    let desktop = Desktop::new();
    let prefs = AppPrefs {
        show_key_popups: true,
        ..AppPrefs::desktop()
    };
    let modules = desktop.load_settings(&MemoryStorage::new());
    let mut cat = desktop.driver(&prefs, modules, PhysicalLayout::PcAnsi, 7, None);
    assert!(cat.set_width(prefs.size.width(), 1.0));
    cat.step(0.0, Pointer::Untracked);
    (cat, KeyRoute::new(desktop.stats(), PhysicalLayout::PcAnsi))
}

/// Windows' flow, as the app makes it: Raw Input's queue, and the gate held shut for
/// [`EXIT_HOLD`] after a field loses the focus.
fn windows() -> App<Win, RawQueue<FakeOs>> {
    let (cat, route) = cat_and_route();
    let keyboard = Keyboard::new(Win::default(), PhysicalLayout::PcAnsi);
    App {
        flow: KeyFlow::new(keyboard, route.with_exit_hold(EXIT_HOLD)),
        queue: RawQueue::new(FakeOs::default()),
        cat,
        t: 0.0,
        frames: vec![],
    }
}

/// Linux's flow, as the app makes it: keys one at a time, nothing queued.
fn linux() -> App<Evdev, ()> {
    let (cat, route) = cat_and_route();
    let keyboard = Keyboard::new(Evdev::default(), PhysicalLayout::PcAnsi);
    App {
        flow: KeyFlow::new(keyboard, route),
        queue: (),
        cat,
        t: 0.0,
        frames: vec![],
    }
}

impl<T: Translator, Q: KeyQueue<T>> App<T, Q> {
    /// Frames until `to`, each frame's drawn keys and eyes kept.
    fn frames_until(&mut self, to: f64) {
        while self.t + 1.0 / FPS <= to + 1e-9 {
            self.t += 1.0 / FPS;
            self.cat.step(self.t, Pointer::Untracked);
            let drawn = self
                .cat
                .renderer()
                .cat()
                .down_keys()
                .iter()
                .copied()
                .collect();
            self.frames.push((self.t, drawn, self.secure_on()));
        }
    }

    /// The loop's turn at `t` (the frames before it first).
    fn turn(&mut self, t: f64) -> Flowed {
        self.frames_until(t);
        self.flow.turn(&mut self.queue, t, &mut self.cat, day)
    }

    /// The password watcher's message at `t`.
    fn focus(&mut self, m: FocusMessage, t: f64) -> Flowed {
        self.frames_until(t);
        self.flow
            .focus_message(m, &mut self.queue, t, &mut self.cat, day)
    }

    /// The lock watcher's message at `t` (Linux).
    fn lock(&mut self, on: bool, t: f64) -> Flowed {
        self.frames_until(t);
        self.flow
            .lock_message(on, &mut self.queue, t, &mut self.cat, day)
    }

    /// A key from the reader at `t` (Linux).
    fn key(&mut self, key: T::Key, press: Press, t: f64) -> Flowed {
        self.frames_until(t);
        self.flow.key(key, press, t, &mut self.cat, day)
    }

    fn keys_today(&self) -> i64 {
        self.flow.route().stats().report(DAY).unwrap().today.keys
    }

    fn last_key_at(&self) -> f64 {
        self.cat.session().cat().brain.facts().last_key_at
    }

    fn secure_on(&self) -> bool {
        self.cat.session().cat().brain.facts().secure_on
    }

    fn popups(&self) -> Vec<String> {
        let popups = self.cat.session().popups();
        popups.iter().map(|p| p.text.clone()).collect()
    }
}

impl<Q: KeyQueue<Win>> App<Win, Q> {
    fn calls(&self) -> &[Call] {
        &self.flow.keyboard().translator().calls
    }
}

impl<Q: KeyQueue<Evdev>> App<Evdev, Q> {
    fn calls(&self) -> &[Call] {
        &self.flow.keyboard().translator().calls
    }
}

impl App<Win, RawQueue<FakeOs>> {
    /// Records the window procedure queued (taken at the loop's next turn, or before a message).
    fn queue_input(&mut self, inputs: impl IntoIterator<Item = Input>) {
        self.queue.os_mut().queued.extend(inputs);
    }
}

/// Final review, Important 1 (the exit race): a password manager auto-types the rest of a
/// password and Tab (KeePass `{PASSWORD}{TAB}`) into a field while the loop is stalled. Their
/// records wait in the window procedure's queue when UI Automation's "focus left" arrives, and
/// more wait in Windows' own queue behind it: Windows hands the loop a posted message (the
/// watcher's) before pending input. None of them reaches the statistics, the brain or the
/// pop-ups, nor is drawn, nor makes text: the records queued before the message are taken with
/// the gate still shut, and the gate opens only [`EXIT_HOLD`] after it. The eyes stay covered
/// until then; the next key reaches all three.
#[test]
fn keys_queued_before_a_focus_left_message_are_dropped() {
    let mut app = windows();
    assert!(
        !app.focus(FocusMessage::Detection(Detection::Watching), 0.1)
            .redraw
    );
    let before = app.last_key_at();

    // The field takes the focus; P typed in it, in a turn of its own: dropped.
    assert!(app.focus(FocusMessage::PasswordFocused(true), 0.5).redraw);
    assert!(app.secure_on());
    app.queue_input(tap(P.0, P.1, 600));
    assert_eq!(app.turn(0.6).reached, 0);

    // Auto-type: W, D and Tab queued, the loop stalled; then the watcher's "focus left".
    app.queue_input(tap(W.0, W.1, 700).into_iter().chain(tap(D.0, D.1, 710)));
    app.queue_input(tap(TAB.0, TAB.1, 720));
    let left = 0.8;
    let flowed = app.focus(FocusMessage::PasswordFocused(false), left);
    assert_eq!(flowed.reached, 0);
    // The records still in Windows' queue behind the message (a 2 auto-typed into the field):
    // dispatched to the window procedure after it, taken at the loop's next turn.
    app.queue_input(tap(TWO.0, TWO.1, 730));
    let flowed = app.turn(left + 0.01);
    assert_eq!(flowed.reached, 0);
    assert_eq!(
        flowed.wake,
        Some(left + EXIT_HOLD),
        "the loop wakes to open the gate"
    );

    app.frames_until(left + EXIT_HOLD - 0.02);
    assert_eq!(app.keys_today(), 0, "no key counted");
    assert_eq!(app.last_key_at(), before, "no key time");
    assert!(app.popups().is_empty(), "{:?}", app.popups());
    assert_eq!(app.cat.renderer().cat().popup_count(), 0);
    assert!(app.frames.iter().all(|(_, drawn, _)| drawn.is_empty()));
    assert!(
        app.calls().iter().all(|(_, _, _, asked)| !asked),
        "{:?}",
        app.calls()
    );
    // The eyes stay covered from the field's focus to the gate's opening.
    assert!(
        app.frames
            .iter()
            .filter(|(t, _, _)| *t > 0.55)
            .all(|(_, _, covered)| *covered)
    );

    // The gate opens EXIT_HOLD after the message: the eyes uncover, and the next key reaches
    // the statistics, the brain and the pop-ups.
    assert!(app.turn(left + EXIT_HOLD).redraw);
    assert!(!app.secure_on());
    assert!(!app.flow.route().is_focused());
    app.queue_input(tap(K.0, K.1, 1100));
    let k = 1.1;
    assert_eq!(app.turn(k).reached, 2, "K's down and up");
    app.frames_until(k + 0.2);
    assert_eq!(app.keys_today(), 1);
    assert_eq!(app.last_key_at(), k);
    assert_eq!(app.popups(), ["k"]);
}

/// The exit hold ends at its time even when a watcher's message comes before the loop's turn
/// that would end it (and no key-down's check re-reads the gate): the message meets the gate
/// open, the eyes uncover, and the keys after it reach the cat.
#[test]
fn a_message_after_the_hold_meets_the_gate_open() {
    let mut app = windows();
    app.focus(FocusMessage::PasswordFocused(true), 0.5);
    app.focus(FocusMessage::PasswordFocused(false), 0.8);
    assert!(app.secure_on(), "held");
    let flowed = app.focus(FocusMessage::Detection(Detection::Watching), 1.0);
    assert!(flowed.redraw, "the hold ended");
    assert!(!app.secure_on() && !app.flow.route().is_focused());
    app.queue_input(tap(K.0, K.1, 1100));
    assert_eq!(app.turn(1.1).reached, 2, "K's down and up");
}

/// The order's first rule alone (a route without the exit hold): the keys waiting when a
/// watcher's message comes meet the gate shut if it is shut on either side of the message. A
/// field losing the focus: its last keys, queued before the message, are taken before the gate
/// opens. A field taking the focus: keys queued before the message, which may have been typed
/// into it before the watcher said so, are taken after the gate shuts. Without the hold, a key
/// still in Windows' own queue behind the "focus left" would pass: the hold's reason.
#[test]
fn queued_keys_meet_the_gate_shut_on_either_side_of_a_message() {
    let (cat, route) = cat_and_route();
    let mut app = App {
        flow: KeyFlow::new(Keyboard::new(Win::default(), PhysicalLayout::PcAnsi), route),
        queue: RawQueue::new(FakeOs::default()),
        cat,
        t: 0.0,
        frames: vec![],
    };
    // Into a field: D, queued as the field took the focus.
    app.queue_input(tap(D.0, D.1, 400));
    assert_eq!(
        app.focus(FocusMessage::PasswordFocused(true), 0.5).reached,
        0
    );
    // Out of it: W, queued as it lost the focus.
    app.queue_input(tap(W.0, W.1, 700));
    let flowed = app.focus(FocusMessage::PasswordFocused(false), 0.8);
    assert_eq!(flowed.reached, 0);
    assert!(!app.secure_on(), "no hold: the gate opened");
    assert_eq!(app.keys_today(), 0);
    // A key behind the message in Windows' queue passes without the hold.
    app.queue_input(tap(TWO.0, TWO.1, 730));
    assert_eq!(app.turn(0.81).reached, 2);
}

/// Final review, M4: Windows' session lock comes in the window procedure's queue, after the keys
/// typed before it (J, then Win+L). Those keys reach the cat before the lock shuts the gate; the
/// keys held are let go; the eyes are covered. The unlock opens the gate at once (no field lost
/// the focus): the next key reaches the cat.
#[test]
fn keys_before_the_lock_reach_the_cat_first() {
    let mut app = windows();
    app.queue_input(tap(J.0, J.1, 1000));
    app.queue_input([Input::Session { locked: Some(true) }]);
    let flowed = app.turn(1.1);
    assert!(flowed.redraw);
    assert_eq!(flowed.reached, 2, "J's down and up, before the lock");
    assert!(app.flow.route().is_focused() && app.secure_on());
    app.frames_until(1.3);
    assert_eq!(app.keys_today(), 1);
    assert_eq!(app.last_key_at(), 1.1);

    app.queue_input([Input::Session {
        locked: Some(false),
    }]);
    app.queue_input(tap(K.0, K.1, 9000));
    let flowed = app.turn(9.0);
    assert_eq!(flowed.reached, 2);
    assert!(!app.secure_on());
    assert_eq!(app.keys_today(), 2);
}

/// Final review, M2 (re-graded Important): while the gate is shut (a password field has the
/// focus, or the session is locked) no key's text is made: the translator sees every key (its
/// state stays right: Shift pressed in the field is still held after it) but isn't asked for
/// text. Outside, it is. Linux's keys one at a time, and Windows' turns.
#[test]
fn no_text_is_made_while_the_gate_is_shut() {
    let asked = |calls: &[Call]| -> Vec<bool> { calls.iter().map(|c| c.3).collect() };

    // Linux.
    let mut app = linux();
    app.key(ev::KEY_A, Press::Down, 0.2);
    app.key(ev::KEY_A, Press::Up, 0.25);
    assert_eq!(asked(app.calls()), [true, false], "a down's text is asked");
    app.focus(FocusMessage::PasswordFocused(true), 0.5);
    let from = app.calls().len();
    app.key(ev::KEY_LEFTSHIFT, Press::Down, 0.6);
    app.key(ev::KEY_H, Press::Down, 0.7);
    app.key(ev::KEY_H, Press::Repeat, 0.75);
    app.key(ev::KEY_H, Press::Up, 0.8);
    let field = &app.calls()[from..];
    assert_eq!(field.len(), 4, "every key seen");
    assert!(field.iter().all(|c| !c.3), "{field:?}");
    // The field loses the focus with Shift still down: J types "J".
    app.focus(FocusMessage::PasswordFocused(false), 1.0);
    let flowed = app.key(ev::KEY_J, Press::Down, 1.6);
    assert_eq!(flowed.reached, 1);
    let last = app.calls().last().unwrap();
    assert_eq!(
        (last.0, last.2.as_slice(), last.3),
        (Some(KeyCode::J), [KeyCode::LEFT_SHIFT].as_slice(), true)
    );
    app.frames_until(1.8);
    assert_eq!(app.popups(), ["J"]);
    app.key(ev::KEY_J, Press::Up, 1.85);
    app.key(ev::KEY_LEFTSHIFT, Press::Up, 1.9);
    // The lock screen.
    app.lock(true, 2.0);
    let from = app.calls().len();
    app.key(ev::KEY_P, Press::Down, 2.1);
    app.key(ev::KEY_P, Press::Up, 2.2);
    assert_eq!(asked(&app.calls()[from..]), [false, false]);
    app.lock(false, 3.0);
    app.key(ev::KEY_K, Press::Down, 3.1);
    assert!(app.calls().last().unwrap().3);

    // Windows: a turn in a field, and one at a lock (keys before the lock are outside).
    let mut app = windows();
    app.focus(FocusMessage::PasswordFocused(true), 0.5);
    app.queue_input(tap(P.0, P.1, 600));
    app.turn(0.6);
    assert_eq!(asked(app.calls()), [false, false]);
    app.focus(FocusMessage::PasswordFocused(false), 1.0);
    app.turn(1.0 + EXIT_HOLD);
    app.queue_input(tap(J.0, J.1, 2000));
    app.queue_input([Input::Session { locked: Some(true) }]);
    app.turn(2.0);
    assert_eq!(asked(&app.calls()[2..]), [true, false], "J before the lock");
    // Windows' secure desktop sends nothing, but a record the lock notification overtook
    // would be dropped without text.
    app.queue_input(tap(W.0, W.1, 2100));
    app.turn(2.1);
    assert_eq!(asked(&app.calls()[4..]), [false, false]);
}
