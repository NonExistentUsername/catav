//! Password fields (spec §2, §4; Review Focus 3): while one has focus, no key reaches the cat's
//! brain, its statistics or its pop-ups; the keys held as it takes focus are let go, and the cat
//! covers its eyes. The focus comes from a `FocusSource` on a thread of its own, as the app's do
//! (UI Automation on Windows, AT-SPI on Linux): here a fake one the test drives, its messages
//! taken by the test as the app's loop takes them, through the same `KeyRoute`.
//!
//! On Linux, the AT-SPI watcher is also run against a live accessibility bus when the session has
//! one (Docker: `dbus-run-session` with at-spi2-core), with a fake application on that bus.

use catav_core::behavior::modes::mode::Mode;
use catav_core::behavior::settings_storage::MemoryStorage;
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_core::stats::LocalDay;
use catav_desktop::keys::table::{self, evdev_codes as ev};
use catav_desktop::keys::{Keyboard, Press, Translator};
use catav_desktop::secure::lock::{LockMessage, LockPart, LockReporter, LockSource, spawn_lock};
use catav_desktop::secure::{
    Detection, ES_PASSWORD, FocusMessage, FocusSource, KeyRoute, Reporter, is_password_edit,
    spawn_source,
};
use catav_shell::app::Desktop;
use catav_shell::driver::{CatDriver, Pointer};
use catav_shell::prefs::AppPrefs;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const DAY: LocalDay = LocalDay {
    year: 2026,
    month: 12,
    day: 4,
};

/// The frames' rate in these tests.
const FPS: f64 = 30.0;

/// A focus source the test drives: it watches (always able to), then reports each focus it is
/// sent, until the loop is gone.
struct FakeFocus(mpsc::Receiver<bool>);

impl FocusSource for FakeFocus {
    fn watch(self, mut report: Reporter) {
        if !report.detection(Detection::Watching) {
            return;
        }
        for on in self.0 {
            if !report.focused(on) {
                return;
            }
        }
    }
}

fn key(kind: KeyEventKind, code: KeyCode, chars: &str, modifiers: ModifierSet, t: f64) -> KeyEvent {
    KeyEvent {
        kind,
        code,
        is_repeat: false,
        characters: chars.to_string(),
        modifiers,
        time: t,
    }
}

fn down(code: KeyCode, chars: &str, t: f64) -> KeyEvent {
    key(KeyEventKind::Down, code, chars, ModifierSet::EMPTY, t)
}

fn up(code: KeyCode, t: f64) -> KeyEvent {
    key(KeyEventKind::Up, code, "", ModifierSet::EMPTY, t)
}

/// The app's loop around one cat: frames at 30 fps, keys and the watcher's messages between them.
struct Loop {
    cat: CatDriver,
    route: KeyRoute,
    /// The last frame's time.
    t: f64,
    /// Each frame's time and mode.
    modes: Vec<(f64, &'static str)>,
}

impl Loop {
    /// The desktop's cat, with pop-ups on (to show that nothing pops).
    fn new() -> Loop {
        let desktop = Desktop::new();
        let prefs = AppPrefs {
            show_key_popups: true,
            ..AppPrefs::desktop()
        };
        let modules = desktop.load_settings(&MemoryStorage::new());
        let mut cat = desktop.driver(&prefs, modules, PhysicalLayout::PcAnsi, 7, None);
        assert!(cat.set_width(prefs.size.width(), 1.0));
        cat.step(0.0, Pointer::Untracked);
        Loop {
            cat,
            route: KeyRoute::new(desktop.stats(), PhysicalLayout::PcAnsi),
            t: 0.0,
            modes: vec![],
        }
    }

    /// Frames until `to`, each frame's mode kept.
    fn frames_until(&mut self, to: f64) {
        while self.t + 1.0 / FPS <= to + 1e-9 {
            self.t += 1.0 / FPS;
            self.cat.step(self.t, Pointer::Untracked);
            self.modes.push((self.t, self.cat.mode_name()));
        }
    }

    /// A key at its time (the frames before it first), through the route as the app delivers
    /// it: whether it reached the cat.
    fn key(&mut self, e: KeyEvent) -> bool {
        self.frames_until(e.time);
        self.route
            .key(e, PhysicalLayout::PcAnsi, DAY, &mut self.cat)
            .reached
    }

    /// A message from the watcher at `t` (the frames before it first), as the app applies it:
    /// whether the cat was told something.
    fn focus_message(&mut self, m: FocusMessage, t: f64) -> bool {
        self.frames_until(t);
        self.route.focus_message(m, t, &mut self.cat)
    }

    fn keys_today(&self) -> i64 {
        self.route.stats().report(DAY).unwrap().today.keys
    }

    fn last_key_at(&self) -> f64 {
        self.cat.session().cat().brain.facts().last_key_at
    }

    fn secure_on(&self) -> bool {
        self.cat.session().cat().brain.facts().secure_on
    }

    /// The keys the frame shows down.
    fn drawn_down(&self) -> Vec<KeyCode> {
        let drawn = self.cat.renderer().cat().down_keys();
        drawn.iter().copied().collect()
    }
}

/// Review Focus 3: a password field takes focus while Shift and J are held (pop-ups on). The
/// held keys are let go in the cat (no paw stays down) and the cat is told; it covers its eyes,
/// and keeps them covered while the person types in the field, past the brain's 3 s window
/// after the last key it saw (the field's keys are reported as the keyboard's use, nothing
/// more). Nothing typed in the field reaches the brain (no key time, no paw, no drawn key), the
/// statistics (no key counted) or the pop-ups (none, kept or drawn). When the focus leaves, the
/// eyes uncover, a key still held from the field stays out, and the next key reaches all three.
#[test]
fn password_focus_drops_keys_and_covers_eyes() {
    let mut app = Loop::new();
    let (focus, focus_rx) = mpsc::channel::<bool>();
    let (to_loop, from_watcher) = mpsc::channel::<FocusMessage>();
    spawn_source(FakeFocus(focus_rx), move |m| to_loop.send(m).is_ok()).unwrap();
    let next = || {
        from_watcher
            .recv_timeout(Duration::from_secs(10))
            .expect("a message from the watcher")
    };

    // The watcher is up.
    let m = next();
    assert_eq!(m, FocusMessage::Detection(Detection::Watching));
    assert!(!app.focus_message(m, 0.2));
    assert_eq!(app.route.detection(), Some(Detection::Watching));

    // Shift and J held: J counted and popped up, both pressed by the paws.
    let shift = ModifierSet::SHIFT;
    let shift_down = key(
        KeyEventKind::FlagsChanged { is_down: true },
        KeyCode::LEFT_SHIFT,
        "",
        shift,
        1.0,
    );
    assert!(app.key(shift_down));
    assert!(app.key(key(KeyEventKind::Down, KeyCode::J, "J", shift, 1.3)));
    app.frames_until(1.45);
    assert_eq!(app.keys_today(), 1, "J (a modifier isn't a key there)");
    assert_eq!(app.last_key_at(), 1.3);
    assert!(app.cat.session().popups().iter().any(|p| p.text == "J"));
    assert!(app.cat.renderer().cat().popup_count() > 0);
    let held = app.drawn_down();
    assert!(
        held.contains(&KeyCode::J) && held.contains(&KeyCode::LEFT_SHIFT),
        "{held:?}"
    );

    // The password field takes focus at 1.5: both paws let go at once.
    focus.send(true).unwrap();
    let m = next();
    assert_eq!(m, FocusMessage::PasswordFocused(true));
    assert!(app.focus_message(m, 1.5));
    assert!(app.route.is_focused());
    assert!(app.secure_on());
    app.frames_until(1.6);
    assert!(app.drawn_down().is_empty(), "{:?}", app.drawn_down());

    // The person types "hunter2", Return, with a key repeat and Shift, until 7.2: more than the
    // brain's 3 s window after the last key it saw (1.3).
    let secret: [(KeyCode, &str); 8] = [
        (KeyCode::H, "h"),
        (KeyCode::U, "u"),
        (KeyCode::N, "n"),
        (KeyCode::T, "t"),
        (KeyCode::E, "e"),
        (KeyCode::R, "r"),
        (KeyCode::TWO, "2"),
        (KeyCode::RETURN, "\r"),
    ];
    let mut t = 1.7;
    for (i, (code, chars)) in secret.iter().enumerate() {
        if i == 4 {
            let shift_down = key(
                KeyEventKind::FlagsChanged { is_down: true },
                KeyCode::RIGHT_SHIFT,
                "",
                shift,
                t - 0.05,
            );
            assert!(!app.key(shift_down));
        }
        assert!(!app.key(down(*code, chars, t)), "{code:?} reached the cat");
        if i == 2 {
            let mut repeat = down(*code, chars, t + 0.05);
            repeat.is_repeat = true;
            assert!(!app.key(repeat));
        }
        // Return is still down when the focus leaves.
        if *code != KeyCode::RETURN {
            assert!(!app.key(up(*code, t + 0.1)));
        }
        if i == 4 {
            let shift_up = key(
                KeyEventKind::FlagsChanged { is_down: false },
                KeyCode::RIGHT_SHIFT,
                "",
                ModifierSet::EMPTY,
                t + 0.15,
            );
            assert!(!app.key(shift_up));
        }
        // Nothing drawn down, nothing popped up, at any frame.
        app.frames_until(t + 0.6);
        assert!(app.drawn_down().is_empty(), "{:?}", app.drawn_down());
        let popups = app.cat.session().popups();
        assert!(popups.iter().all(|p| p.at < 1.5), "{popups:?}");
        assert_eq!(app.cat.renderer().cat().popup_count(), popups.len());
        t += 0.8;
    }
    assert!(t - 0.8 > 1.3 + 3.0 + 1.0);
    // The eyes were covered from the first frames on, to the end.
    for (now, mode) in &app.modes {
        if *now > 1.6 {
            assert_eq!(*mode, Mode::COVERING_EYES.name(), "at {now:.2}");
        }
    }
    assert_eq!(app.cat.session().status_text(), "Not looking");
    // Nothing reached the brain, the statistics or the pop-ups.
    assert_eq!(app.last_key_at(), 1.3, "no key time");
    assert_eq!(app.keys_today(), 1, "no key counted");
    assert!(app.route.stats().wpm(t).is_none());
    assert!(app.cat.session().popups().is_empty());
    assert_eq!(app.cat.renderer().cat().popup_count(), 0);

    // The focus leaves; Return, held from the field, comes up after, and stays out.
    focus.send(false).unwrap();
    let m = next();
    assert_eq!(m, FocusMessage::PasswordFocused(false));
    let left = t;
    assert!(app.focus_message(m, left));
    assert!(!app.route.is_focused());
    assert!(!app.secure_on());
    assert!(!app.key(up(KeyCode::RETURN, left + 0.1)));
    app.frames_until(left + 0.5);
    assert_ne!(app.cat.mode_name(), Mode::COVERING_EYES.name());

    // The next key reaches all three.
    let k = left + 0.6;
    assert!(app.key(down(KeyCode::K, "k", k)));
    app.frames_until(k + 0.2);
    assert_eq!(app.keys_today(), 2);
    assert_eq!(app.last_key_at(), k);
    assert!(app.cat.session().popups().iter().any(|p| p.text == "k"));
    assert!(app.drawn_down().contains(&KeyCode::K));
}

/// The watcher reports changes only: the detection once, each focus change once (a field that
/// keeps focus, or a first "not focused", says nothing), and a watcher that loses its source
/// says the focus left before it says it can't tell. Once the loop is gone it says so, and
/// sends nothing more.
#[test]
fn the_reporter_sends_changes_only() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let open = Arc::new(Mutex::new(true));
    let mut report = {
        let (sent, open) = (sent.clone(), open.clone());
        Reporter::new(move |m| {
            sent.lock().unwrap().push(m);
            *open.lock().unwrap()
        })
    };
    assert!(report.focused(false));
    assert!(report.detection(Detection::Watching));
    assert!(report.detection(Detection::Watching));
    assert!(report.focused(true));
    assert!(report.focused(true));
    assert!(report.focused(false));
    assert!(report.focused(true));
    assert!(report.unavailable("test"));
    assert!(report.unavailable("test"));
    assert!(report.focused(false));
    assert!(report.detection(Detection::Watching));
    use FocusMessage::{Detection as D, PasswordFocused as F};
    assert_eq!(
        *sent.lock().unwrap(),
        [
            D(Detection::Watching),
            F(true),
            F(false),
            F(true),
            F(false),
            D(Detection::Unavailable),
            D(Detection::Watching),
        ]
    );

    *open.lock().unwrap() = false;
    assert!(!report.focused(true), "the loop is gone");
    assert!(!report.focused(false));
    assert!(!report.detection(Detection::Unavailable));
    assert_eq!(sent.lock().unwrap().len(), 8, "nothing after");
}

/// A watcher that can't tell (no accessibility bus, UI Automation failed) never holds keys: the
/// focus it last reported is let go, and keys reach the cat. Messages for the probe's cat are
/// only noted.
#[test]
fn an_unavailable_watcher_holds_no_keys() {
    let mut app = Loop::new();
    assert_eq!(app.route.detection(), None);
    assert!(app.focus_message(FocusMessage::PasswordFocused(true), 0.5));
    assert!(!app.key(down(KeyCode::J, "j", 0.6)));
    assert!(
        app.focus_message(FocusMessage::Detection(Detection::Unavailable), 0.7),
        "the focus is let go"
    );
    assert!(!app.route.is_focused());
    assert!(!app.secure_on());
    assert_eq!(app.route.detection(), Some(Detection::Unavailable));
    assert!(!app.key(up(KeyCode::J, 0.8)), "J went down in the field");
    assert!(app.key(down(KeyCode::K, "k", 0.9)));
    assert_eq!(app.keys_today(), 1);
    assert_eq!(Detection::Watching.describe(), "watched");
    assert_eq!(Detection::Unavailable.describe(), "not detectable");
}

/// An evdev-like translator: the table's codes, the 102nd key, no text.
struct Evdev;

impl Translator for Evdev {
    type Key = u16;

    fn code(&self, key: u16, layout: PhysicalLayout) -> Option<KeyCode> {
        table::from_evdev(key, layout)
    }

    fn is_iso_key(&self, key: u16) -> bool {
        key == ev::KEY_102ND
    }

    fn translate(&mut self, _key: u16, _press: Press, _held: &[KeyCode], _text: bool) -> String {
        String::new()
    }

    fn caps_lock(&self) -> bool {
        false
    }
}

/// The cat's keyboard shape: the session's and the renderer's (they always agree).
fn cats_layout(cat: &CatDriver) -> PhysicalLayout {
    let session = cat.session().cat().geometry().layout;
    assert_eq!(session, cat.renderer().geometry().layout);
    session
}

/// An ISO keyboard's 102nd key typed in a password field teaches neither the keyboard nor the
/// cat its shape: the cat's keyboard changing then would show that the password has that key
/// ("<", ">", "|" on German keyboards). Nor does it after the field: the next key outside keeps
/// the cat on ANSI. The same key typed outside a field turns both ISO.
#[test]
fn an_iso_key_in_a_password_field_keeps_the_keyboard() {
    let mut app = Loop::new();
    let mut keyboard = Keyboard::new(Evdev, PhysicalLayout::PcAnsi);
    // A key as the app's reader hands it on: the keyboard readied, the key made, then routed.
    let mut type_key = |app: &mut Loop, key: u16, press: Press, t: f64| {
        app.frames_until(t);
        app.route.ready(&mut keyboard);
        let e = keyboard.key(key, press, t).expect("a key the cat has");
        let routed = app.route.key(e, keyboard.layout(), DAY, &mut app.cat);
        (routed, keyboard.layout())
    };

    assert!(app.focus_message(FocusMessage::PasswordFocused(true), 0.5));
    for (key, t) in [(ev::KEY_A, 0.6), (ev::KEY_102ND, 0.8)] {
        let (routed, layout) = type_key(&mut app, key, Press::Down, t);
        assert!(!routed.reached && !routed.relayout);
        assert_eq!(layout, PhysicalLayout::PcAnsi, "the keyboard didn't learn");
        let (routed, _) = type_key(&mut app, key, Press::Up, t + 0.1);
        assert!(!routed.reached);
    }
    assert_eq!(cats_layout(&app.cat), PhysicalLayout::PcAnsi);

    // After the field, a plain key: still ANSI.
    assert!(app.focus_message(FocusMessage::PasswordFocused(false), 1.2));
    let (routed, layout) = type_key(&mut app, ev::KEY_A, Press::Down, 1.4);
    assert!(routed.reached && !routed.relayout);
    assert_eq!(layout, PhysicalLayout::PcAnsi);
    type_key(&mut app, ev::KEY_A, Press::Up, 1.5);
    assert_eq!(cats_layout(&app.cat), PhysicalLayout::PcAnsi);

    // The 102nd key outside a field: the keyboard and the cat turn ISO.
    let (routed, layout) = type_key(&mut app, ev::KEY_102ND, Press::Down, 1.7);
    assert!(routed.reached && routed.relayout);
    assert_eq!(layout, PhysicalLayout::PcIso);
    assert_eq!(cats_layout(&app.cat), PhysicalLayout::PcIso);
    assert_eq!(app.keys_today(), 2);
}

/// Windows' synchronous check, with a fake query: a Win32 password edit with the focus counts at
/// once, before the watcher's event (keys held let go, the eyes covered, keys dropped). The
/// watcher's word then replaces it. While the watcher says a field has the focus the query isn't
/// asked; a watcher that can no longer tell leaves the check's word standing.
#[test]
fn a_password_edit_counts_before_the_watchers_event() {
    let mut app = Loop::new();
    let asked = std::cell::Cell::new(0);
    let query = |answer: bool| {
        let asked = &asked;
        move || {
            asked.set(asked.get() + 1);
            answer
        }
    };
    assert!(!app.focus_message(FocusMessage::Detection(Detection::Watching), 0.1));
    assert!(app.key(down(KeyCode::J, "j", 0.2)));

    // A key-down in an ES_PASSWORD edit, the event not yet come.
    app.frames_until(0.5);
    assert!(app.route.check_focus(query(true), 0.5, &mut app.cat));
    assert!(app.route.is_focused() && app.secure_on());
    assert!(!app.key(down(KeyCode::H, "h", 0.5)));
    assert!(!app.key(up(KeyCode::J, 0.55)), "J was let go at the focus");
    // The event comes: nothing new; the query isn't asked while it stands.
    assert!(!app.focus_message(FocusMessage::PasswordFocused(true), 0.52));
    assert!(!app.route.check_focus(query(false), 0.6, &mut app.cat));
    assert_eq!(asked.get(), 1);
    assert!(app.route.is_focused());
    // The focus leaves: the watcher says so; the check, asked again, agrees.
    assert!(app.focus_message(FocusMessage::PasswordFocused(false), 0.8));
    assert!(!app.route.is_focused());
    assert!(!app.focus_message(FocusMessage::Detection(Detection::Unavailable), 0.85));
    assert!(
        !app.route.is_focused(),
        "the watcher's word replaced the check's"
    );
    assert!(!app.route.check_focus(query(false), 0.9, &mut app.cat));
    assert_eq!(asked.get(), 2);
    assert!(app.key(down(KeyCode::K, "k", 0.9)));

    // Without the watcher's word, the check alone: on, then off at the next key-down elsewhere.
    assert!(app.route.check_focus(query(true), 1.0, &mut app.cat));
    assert!(!app.focus_message(FocusMessage::Detection(Detection::Unavailable), 1.05));
    assert!(app.route.is_focused(), "the check still says so");
    assert!(!app.key(down(KeyCode::L, "l", 1.1)));
    assert!(app.route.check_focus(query(false), 1.2, &mut app.cat));
    assert!(!app.route.is_focused() && !app.secure_on());
    assert!(app.key(down(KeyCode::M, "m", 1.3)));
    assert_eq!(app.keys_today(), 3, "J, K and M");
}

/// The synchronous check's test of a window: an edit control (the system's, WinForms', a rich
/// edit; any case) with `ES_PASSWORD`. Other classes use that bit for other things.
#[test]
fn a_password_edit_is_an_edit_with_es_password() {
    const WS_CHILD: u32 = 0x4000_0000;
    for class in [
        "Edit",
        "EDIT",
        "WindowsForms10.EDIT.app.0.141b42a_r6_ad1",
        "RichEdit20W",
        "RICHEDIT50W",
    ] {
        assert!(is_password_edit(class, WS_CHILD | ES_PASSWORD), "{class}");
        assert!(!is_password_edit(class, WS_CHILD), "{class}");
    }
    for class in [
        "Button",
        "Static",
        "ComboBox",
        "Chrome_RenderWidgetHostHWND",
        "",
    ] {
        assert!(!is_password_edit(class, WS_CHILD | ES_PASSWORD), "{class}");
    }
}

/// The AT-SPI watcher against the session's accessibility bus, if it has one: a fake application
/// on that bus says an object of its took focus; the watcher asks its role and reports a
/// password field for `PASSWORD_TEXT`, and not for a plain text field, nor once the field says
/// it lost focus, nor once its application left the bus. Without a session or accessibility
/// bus (CI) the test is skipped, saying so.
#[cfg(target_os = "linux")]
#[test]
fn atspi_reports_password_text_focus() {
    use catav_desktop::secure::linux::{AtspiFocus, a11y_address};
    use std::collections::HashMap;
    use zbus::zvariant::Value;

    let Some(address) = a11y_address() else {
        eprintln!("skipped: no accessibility bus in this session");
        return;
    };

    // The fake application: two objects, a password field and a text field.
    struct Object(u32);
    #[zbus::interface(name = "org.a11y.atspi.Accessible")]
    impl Object {
        fn get_role(&self) -> u32 {
            self.0
        }
    }
    let app = zbus::blocking::connection::Builder::address(address.as_str())
        .unwrap()
        .serve_at("/org/a11y/atspi/accessible/1", Object(40))
        .unwrap()
        .serve_at("/org/a11y/atspi/accessible/2", Object(61))
        .unwrap()
        .build()
        .unwrap();
    let focus = |path: &str, on: bool| {
        let props: HashMap<&str, Value> = HashMap::new();
        app.emit_signal(
            None::<()>,
            path,
            "org.a11y.atspi.Event.Object",
            "StateChanged",
            &("focused", i32::from(on), 0i32, Value::I32(0), props),
        )
        .unwrap();
    };

    let (to_loop, from_watcher) = mpsc::channel::<FocusMessage>();
    spawn_source(AtspiFocus::new(), move |m| to_loop.send(m).is_ok()).unwrap();
    let next = || {
        from_watcher
            .recv_timeout(Duration::from_secs(10))
            .expect("a message from the watcher")
    };
    // A bus without a registry (a half-set-up session) can't be watched: skipped too.
    if next() != FocusMessage::Detection(Detection::Watching) {
        eprintln!("skipped: the accessibility bus has no registry");
        return;
    }
    // The match rules are in place once it says it watches.
    focus("/org/a11y/atspi/accessible/2", true);
    focus("/org/a11y/atspi/accessible/1", true);
    assert_eq!(next(), FocusMessage::PasswordFocused(true));
    focus("/org/a11y/atspi/accessible/2", true);
    assert_eq!(next(), FocusMessage::PasswordFocused(false));
    focus("/org/a11y/atspi/accessible/1", true);
    assert_eq!(next(), FocusMessage::PasswordFocused(true));
    focus("/org/a11y/atspi/accessible/1", false);
    assert_eq!(next(), FocusMessage::PasswordFocused(false));
    // A text field losing focus says nothing.
    focus("/org/a11y/atspi/accessible/1", true);
    assert_eq!(next(), FocusMessage::PasswordFocused(true));
    focus("/org/a11y/atspi/accessible/2", false);
    assert!(
        from_watcher
            .recv_timeout(Duration::from_millis(500))
            .is_err(),
        "the password field keeps focus"
    );
    // The application leaves while its field has focus: the focus left with it.
    drop(app);
    assert_eq!(next(), FocusMessage::PasswordFocused(false));
}

/// A lock source the test drives: it reports each lock state it is sent as logind's hint, until
/// the loop is gone.
struct FakeLock(mpsc::Receiver<bool>);

impl LockSource for FakeLock {
    fn watch(self, report: LockReporter) {
        if !report.ready(LockPart::Logind) {
            return;
        }
        for on in self.0 {
            if !report.hint(on) {
                return;
            }
        }
    }
}

/// Task 9's privacy carry: a Linux lock screen (GNOME Shell's, KDE's) runs in the session, so
/// evdev reads the keys typed there, the unlock password among them. While the session is
/// locked every key stops at the gate as in a password field: nothing reaches the brain, the
/// statistics or the pop-ups, the keys held as it locks are let go, and the cat covers its eyes.
/// A password field focused under the lock keeps the gate shut after the unlock; the unlock
/// with no field focused opens it.
#[test]
fn locked_screen_drops_keys() {
    let mut app = Loop::new();
    let (lock, lock_rx) = mpsc::channel::<bool>();
    let (to_loop, from_watcher) = mpsc::channel::<LockMessage>();
    spawn_lock(FakeLock(lock_rx), move |m| to_loop.send(m).is_ok()).unwrap();
    let next = || {
        from_watcher
            .recv_timeout(Duration::from_secs(10))
            .expect("a message from the lock watcher")
    };
    assert_eq!(next(), LockMessage::Ready(LockPart::Logind));
    let apply = |app: &mut Loop, m: LockMessage, t: f64| {
        app.frames_until(t);
        match m {
            LockMessage::Locked(on) => app.route.set_locked(on, t, &mut app.cat),
            LockMessage::Ready(_) => false,
        }
    };

    // J held as the screen locks.
    assert!(app.key(down(KeyCode::J, "j", 1.0)));
    assert_eq!(app.keys_today(), 1);
    app.frames_until(1.2);
    assert!(app.drawn_down().contains(&KeyCode::J));
    lock.send(true).unwrap();
    let m = next();
    assert_eq!(m, LockMessage::Locked(true));
    assert!(apply(&mut app, m, 1.5));
    assert!(app.route.is_locked() && app.route.is_focused());
    assert!(app.secure_on());
    app.frames_until(1.6);
    assert!(app.drawn_down().is_empty(), "{:?}", app.drawn_down());

    // The unlock password, typed at the lock screen.
    let mut t = 2.0;
    for (code, c) in [(KeyCode::S, "s"), (KeyCode::E, "e"), (KeyCode::C, "c")] {
        assert!(!app.key(down(code, c, t)), "{code:?} reached the cat");
        assert!(!app.key(up(code, t + 0.08)));
        app.frames_until(t + 0.3);
        assert!(app.drawn_down().is_empty());
        t += 0.4;
    }
    assert_eq!(app.keys_today(), 1, "no key counted");
    assert_eq!(app.last_key_at(), 1.0, "no key time");
    assert!(app.cat.session().popups().iter().all(|p| p.at < 1.5));

    // A password field takes the focus under the lock; the unlock leaves its gate shut.
    assert!(!app.focus_message(FocusMessage::PasswordFocused(true), t));
    lock.send(false).unwrap();
    let m = next();
    assert_eq!(m, LockMessage::Locked(false));
    assert!(!apply(&mut app, m, t + 0.1), "still a password field");
    assert!(!app.route.is_locked() && app.route.is_focused());
    assert!(!app.key(down(KeyCode::X, "x", t + 0.2)));
    assert!(!app.key(up(KeyCode::X, t + 0.25)));
    // The field loses the focus: the gate opens; the next key reaches all three.
    assert!(app.focus_message(FocusMessage::PasswordFocused(false), t + 0.3));
    assert!(!app.secure_on());
    assert!(app.key(down(KeyCode::K, "k", t + 0.5)));
    app.frames_until(t + 0.7);
    assert_eq!(app.keys_today(), 2);
    assert_eq!(app.last_key_at(), t + 0.5);
    assert!(app.cat.session().popups().iter().any(|p| p.text == "k"));

    // Locked again and unlocked with no field: closed, then open.
    lock.send(true).unwrap();
    let m = next();
    assert!(apply(&mut app, m, t + 1.0));
    lock.send(false).unwrap();
    let m = next();
    assert!(apply(&mut app, m, t + 2.0));
    assert!(!app.route.is_focused());
    assert!(app.key(down(KeyCode::L, "l", t + 2.2)));
}

/// The lock reporter combines its sources (logind's `LockedHint`, a screen saver's
/// `ActiveChanged`): locked while either says so, a message only when that changes; once the
/// loop is gone it says so.
#[test]
fn the_lock_reporter_combines_its_sources() {
    let sent = Arc::new(Mutex::new(Vec::new()));
    let open = Arc::new(Mutex::new(true));
    let report = {
        let (sent, open) = (sent.clone(), open.clone());
        LockReporter::new(move |m| {
            sent.lock().unwrap().push(m);
            *open.lock().unwrap()
        })
    };
    assert!(report.hint(false), "unlocked to begin with: nothing to say");
    assert!(report.hint(true));
    assert!(report.screensaver(true));
    assert!(report.hint(false), "the screen saver still holds it");
    assert!(report.screensaver(false));
    assert!(report.ready(LockPart::ScreenSaver));
    assert_eq!(
        *sent.lock().unwrap(),
        vec![
            LockMessage::Locked(true),
            LockMessage::Locked(false),
            LockMessage::Ready(LockPart::ScreenSaver),
        ]
    );
    *open.lock().unwrap() = false;
    assert!(!report.hint(true));
    assert!(!report.is_open());
    assert!(!report.hint(false), "nothing more is sent");
    assert_eq!(sent.lock().unwrap().len(), 4);
}

/// A fake logind on the session bus, for the live lock tests (one at a time: they share its
/// name). Its manager knows the session `c7` by id and none by process (`GetSessionByPID` fails, as
/// for an app in a `systemd --user` scope); the session's object is served at its real path and at
/// logind's `auto` alias, whose `PropertiesChanged` logind never sends.
#[cfg(target_os = "linux")]
mod fake_logind {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use zbus::zvariant::{OwnedObjectPath, Value};

    /// Held by each live lock test while it runs.
    pub static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    pub const REAL: &str = "/org/freedesktop/login1/session/c7";
    pub const AUTO: &str = "/org/freedesktop/login1/session/auto";

    struct Manager;
    #[zbus::interface(name = "org.freedesktop.login1.Manager")]
    impl Manager {
        fn get_session(&self, id: &str) -> zbus::fdo::Result<OwnedObjectPath> {
            if id != "c7" {
                return Err(zbus::fdo::Error::Failed("no such session".into()));
            }
            Ok(OwnedObjectPath::try_from(REAL).unwrap())
        }

        #[zbus(name = "GetSessionByPID")]
        fn get_session_by_pid(&self, _pid: u32) -> zbus::fdo::Result<OwnedObjectPath> {
            Err(zbus::fdo::Error::Failed(
                "the process isn't in a session".into(),
            ))
        }
    }

    struct Session(Arc<AtomicBool>);
    #[zbus::interface(name = "org.freedesktop.login1.Session")]
    impl Session {
        #[zbus(property)]
        fn id(&self) -> String {
            "c7".to_string()
        }

        #[zbus(property)]
        fn locked_hint(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }

    /// logind on the bus at `address`, the session locked as `locked` says.
    pub fn serve(address: &str, locked: &Arc<AtomicBool>) -> zbus::blocking::Connection {
        zbus::blocking::connection::Builder::address(address)
            .unwrap()
            .name("org.freedesktop.login1")
            .unwrap()
            .serve_at("/org/freedesktop/login1", Manager)
            .unwrap()
            .serve_at(REAL, Session(locked.clone()))
            .unwrap()
            .serve_at(AUTO, Session(locked.clone()))
            .unwrap()
            .build()
            .unwrap()
    }

    /// The session's `LockedHint` is now `on`: stored, and `PropertiesChanged` sent from the real
    /// path, as logind does.
    pub fn set_locked(logind: &zbus::blocking::Connection, locked: &AtomicBool, on: bool) {
        locked.store(on, Ordering::SeqCst);
        let changed: HashMap<&str, Value> = HashMap::from([("LockedHint", Value::Bool(on))]);
        logind
            .emit_signal(
                None::<()>,
                REAL,
                "org.freedesktop.DBus.Properties",
                "PropertiesChanged",
                &(
                    "org.freedesktop.login1.Session",
                    changed,
                    Vec::<String>::new(),
                ),
            )
            .unwrap();
    }
}

/// Starts `watcher` and waits until both its parts are ready; the messages seen meanwhile.
#[cfg(target_os = "linux")]
fn start_lock_watcher(
    watcher: catav_desktop::secure::lock::LogindLock,
) -> (mpsc::Receiver<LockMessage>, Vec<LockMessage>) {
    let (to_loop, from_watcher) = mpsc::channel::<LockMessage>();
    spawn_lock(watcher, move |m| to_loop.send(m).is_ok()).unwrap();
    let mut seen = vec![];
    while !(seen.contains(&LockMessage::Ready(LockPart::Logind))
        && seen.contains(&LockMessage::Ready(LockPart::ScreenSaver)))
    {
        seen.push(
            from_watcher
                .recv_timeout(Duration::from_secs(10))
                .expect("the watcher's readiness"),
        );
    }
    (from_watcher, seen)
}

/// logind and the screen saver live, when the session has a bus (Docker: `dbus-run-session`): a
/// fake logind on that bus (the watcher is pointed at it as its system bus) has the session
/// locked at start, then unlocks it (`PropertiesChanged` of `LockedHint`); a fake GNOME screen
/// saver turns active and inactive (`ActiveChanged`), and then its bus name goes away while
/// active, which lets the gate open. Without a session bus (CI) the test is skipped, saying so.
#[cfg(target_os = "linux")]
#[test]
fn logind_and_the_screen_saver_are_followed() {
    use catav_desktop::secure::lock::{Bus, LogindLock, SessionRef};
    use std::sync::atomic::AtomicBool;

    let Ok(address) = std::env::var("DBUS_SESSION_BUS_ADDRESS") else {
        eprintln!("skipped: no session bus");
        return;
    };
    let _one = fake_logind::ONE_AT_A_TIME.lock();
    let locked = Arc::new(AtomicBool::new(true));
    let logind = fake_logind::serve(&address, &locked);
    let (from_watcher, seen) = start_lock_watcher(LogindLock {
        system: Bus::Address(address.clone()),
        session_bus: Bus::Address(address.clone()),
        session: SessionRef::Id("c7".to_string()),
    });
    assert!(
        seen.contains(&LockMessage::Locked(true)),
        "locked at start: {seen:?}"
    );
    let next = || {
        from_watcher
            .recv_timeout(Duration::from_secs(10))
            .expect("a message from the lock watcher")
    };

    // Unlocked.
    fake_logind::set_locked(&logind, &locked, false);
    assert_eq!(next(), LockMessage::Locked(false));

    // The screen saver turns on, then off; then on, and its process goes away.
    let saver = zbus::blocking::connection::Builder::address(address.as_str())
        .unwrap()
        .name("org.gnome.ScreenSaver")
        .unwrap()
        .build()
        .unwrap();
    let active = |on: bool| {
        saver
            .emit_signal(
                None::<()>,
                "/org/gnome/ScreenSaver",
                "org.gnome.ScreenSaver",
                "ActiveChanged",
                &(on,),
            )
            .unwrap();
    };
    active(true);
    assert_eq!(next(), LockMessage::Locked(true));
    active(false);
    assert_eq!(next(), LockMessage::Locked(false));
    active(true);
    assert_eq!(next(), LockMessage::Locked(true));
    drop(saver);
    assert_eq!(
        next(),
        LockMessage::Locked(false),
        "a saver that's gone holds nothing"
    );
}

/// logind's session when the app knows neither its id (no `XDG_SESSION_ID`) nor logind its
/// process: the watcher falls back to logind's `auto` alias, which answers calls but never sends
/// `PropertiesChanged`. It takes the real object from the alias's `Id`, so a later lock is seen.
#[cfg(target_os = "linux")]
#[test]
fn logind_auto_session_follows_the_real_object() {
    use catav_desktop::secure::lock::{Bus, LogindLock, SessionRef};
    use std::sync::atomic::AtomicBool;

    let Ok(address) = std::env::var("DBUS_SESSION_BUS_ADDRESS") else {
        eprintln!("skipped: no session bus");
        return;
    };
    let _one = fake_logind::ONE_AT_A_TIME.lock();
    let locked = Arc::new(AtomicBool::new(false));
    let logind = fake_logind::serve(&address, &locked);
    let (from_watcher, seen) = start_lock_watcher(LogindLock {
        system: Bus::Address(address.clone()),
        session_bus: Bus::Address(address.clone()),
        session: SessionRef::Pid(4242),
    });
    assert!(!seen.contains(&LockMessage::Locked(true)), "{seen:?}");
    let next = || {
        from_watcher
            .recv_timeout(Duration::from_secs(10))
            .expect("a message from the lock watcher")
    };
    fake_logind::set_locked(&logind, &locked, true);
    assert_eq!(next(), LockMessage::Locked(true));
    fake_logind::set_locked(&logind, &locked, false);
    assert_eq!(next(), LockMessage::Locked(false));
}
