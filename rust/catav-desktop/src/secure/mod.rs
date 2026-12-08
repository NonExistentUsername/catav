//! Password fields (spec §2, §4): while one has focus, no key reaches the cat's brain, its
//! statistics or its pop-ups, and the cat covers its eyes, as for the Mac's Secure Input.
//!
//! - A [`FocusSource`] watches the focus on a thread of its own ([`spawn_source`]) and tells the
//!   loop through a [`Reporter`] whether a password field has it, and whether it can tell at all
//!   ([`Detection`]): UI Automation on Windows ([`windows`]), AT-SPI on Linux ([`linux`]).
//! - [`KeyRoute`], in the loop, runs every key through the password gate (`KeyGate`) to the
//!   statistics and the cat, and applies the watcher's messages. As a field takes focus the keys
//!   held are let go in the cat, which is told (`SecureInputChanged`: it covers its eyes while
//!   the keyboard is in use). The keys typed in the field are dropped; the cat hears of them only
//!   as the keyboard's use (`ActivityReport`, at most every [`USE_REPORT_INTERVAL`], as the Mac's
//!   idle poll tells it), so its eyes stay covered while the person types. Nor do they teach the
//!   keyboard its shape ([`KeyRoute::ready`]), or change the cat's ([`KeyRoute::key`]): an ISO
//!   keyboard found in a field would show that the password has the key left of Z. Nor is their
//!   text made at all (`ToUnicodeEx`, xkbcommon's UTF-8 aren't asked; [`KeyRoute::ready`]).
//! - Windows: the field's last keys can still be waiting in the loop's queue as the watcher says
//!   it lost the focus, so the gate opens [`EXIT_HOLD`] late ([`KeyRoute::with_exit_hold`],
//!   [`crate::flow`]).
//! - On Windows the loop also asks, before each turn's key-downs, whether the focused window is
//!   a Win32 password edit ([`KeyRoute::check_focus`], [`is_password_edit`]): a synchronous check
//!   that closes most of the gap before UI Automation's event comes.
//! - The session's lock screen shuts the same gate ([`KeyRoute::set_locked`], [`lock`]): on
//!   Linux the lock screen is in the session and evdev reads its keys.
//!
//! Best effort: only apps that report their password fields are covered (the limits are in
//! `linux` and `windows`). Console prompts are never seen, and Java and custom-drawn UI mostly
//! not. A watcher that can't tell says so
//! ([`Detection::Unavailable`]), and keys then always reach the cat (pop-ups are off by default).
//!
//! Privacy: only booleans cross from the watchers. No app, window or element name, and no value,
//! is read into the app, logged or kept.

#[cfg(target_os = "linux")]
pub mod linux;
pub mod lock;
#[cfg(windows)]
pub mod windows;

use crate::keys::{Keyboard, Translator};
use catav_core::behavior::senses::stimulus::ActivityReport;
use catav_core::input::key_event::KeyEvent;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_core::stats::LocalDay;
use catav_shell::driver::CatDriver;
use catav_shell::gate::{Admit, KeyGate};
use catav_shell::stats::StatsTracker;
use std::sync::{Arc, Mutex};

/// Whether the watcher can tell password fields at all (for the tray, later).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Detection {
    /// It watches the focus.
    Watching,
    /// It can't (no accessibility bus, UI Automation failed): no field ever counts as focused.
    Unavailable,
}

impl Detection {
    /// In words, for the probe (and the tray, later).
    pub fn describe(self) -> &'static str {
        match self {
            Detection::Watching => "watched",
            Detection::Unavailable => "not detectable",
        }
    }
}

/// What the watcher tells the loop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FocusMessage {
    /// Whether it can tell.
    Detection(Detection),
    /// A password field gained (`true`) or lost the focus.
    PasswordFocused(bool),
}

/// The watcher's side of the line to the loop: it sends changes only, and says when the loop is
/// gone (the watcher then ends).
pub struct Reporter {
    send: Box<dyn FnMut(FocusMessage) -> bool + Send>,
    focused: bool,
    detection: Option<Detection>,
    /// The loop still takes messages.
    open: bool,
    /// The "can't tell" line was printed.
    logged: bool,
}

impl Reporter {
    /// A reporter sending through `send`, which says whether the loop took the message. Nothing
    /// is focused to begin with.
    pub fn new(send: impl FnMut(FocusMessage) -> bool + Send + 'static) -> Reporter {
        Reporter {
            send: Box::new(send),
            focused: false,
            detection: None,
            open: true,
            logged: false,
        }
    }

    /// A password field has the focus, or not; sent if it changed. False once the loop is gone.
    pub fn focused(&mut self, on: bool) -> bool {
        if on != self.focused {
            self.focused = on;
            self.send(FocusMessage::PasswordFocused(on));
        }
        self.open
    }

    /// Whether the watcher can tell; sent if it changed. False once the loop is gone.
    pub fn detection(&mut self, detection: Detection) -> bool {
        if self.detection != Some(detection) {
            self.detection = Some(detection);
            self.send(FocusMessage::Detection(detection));
        }
        self.open
    }

    /// The watcher can't tell (`why`: what it lacks, in words of its own, never an OS message):
    /// the focus is let go first, and the first time a line says so on stderr. False once the
    /// loop is gone.
    pub fn unavailable(&mut self, why: &'static str) -> bool {
        self.focused(false);
        if !self.logged {
            self.logged = true;
            eprintln!(
                "catav-desktop: password fields can't be detected ({why}); keys always reach the cat"
            );
        }
        self.detection(Detection::Unavailable)
    }

    /// The loop still takes messages.
    pub fn is_open(&self) -> bool {
        self.open
    }

    fn send(&mut self, message: FocusMessage) {
        if self.open {
            self.open = (self.send)(message);
        }
    }
}

/// What watches the focus: it runs on a thread of its own ([`spawn_source`]) until the loop is
/// gone, telling `report` what changes.
pub trait FocusSource: Send + 'static {
    fn watch(self, report: Reporter);
}

/// Starts `source` on the thread "catav-password", its messages sent through `send` (to the
/// loop), which says whether the loop took them. If the thread can't start, the watcher can't
/// tell: that is printed and sent as from any watcher ([`Reporter::unavailable`]), and the error
/// returned.
pub fn spawn_source<S: FocusSource>(
    source: S,
    send: impl FnMut(FocusMessage) -> bool + Send + 'static,
) -> std::io::Result<()> {
    // The reporter comes back if the thread doesn't start.
    let slot = Arc::new(Mutex::new(Some(Reporter::new(send))));
    let taken = slot.clone();
    let started = std::thread::Builder::new()
        .name("catav-password".into())
        .spawn(move || {
            let report = taken.lock().ok().and_then(|mut r| r.take());
            if let Some(report) = report {
                source.watch(report);
            }
        });
    if started.is_err()
        && let Some(mut report) = slot.lock().ok().and_then(|mut r| r.take())
    {
        report.unavailable("no thread for the watcher");
    }
    started.map(drop)
}

/// The style that makes a Win32 edit control hide its text (`ES_PASSWORD`).
pub const ES_PASSWORD: u32 = 0x20;

/// Whether a window of class `class` with style `style` is a Win32 password edit: an edit
/// control (the system's "Edit", WinForms' "WindowsForms10.EDIT.…", the rich edits; class names
/// are compared without case) with [`ES_PASSWORD`]. Other classes use that bit for other things.
pub fn is_password_edit(class: &str, style: u32) -> bool {
    let class = class.to_ascii_lowercase();
    let edit = class == "edit"
        || class.starts_with("richedit")
        || (class.starts_with("windowsforms") && class.contains(".edit."));
    edit && style & ES_PASSWORD != 0
}

/// Windows: how long, in seconds, the password gate stays shut after a password field loses the
/// focus ([`KeyRoute::with_exit_hold`]). The watcher's word is a posted message, which Windows
/// hands the loop before the input still pending: the field's last keys (an auto-typed password
/// and its Tab) may come in the loop's turns just after it. They come at once after the message
/// however long the loop had stalled, so 150 ms is ample; a key the person types within it is
/// dropped like a field's (and its key-up with it).
pub const EXIT_HOLD: f64 = 0.15;

/// At most this often, in seconds, the keys typed in a password field tell the cat the keyboard
/// is in use (the Mac's idle poll runs every half second; the brain covers the eyes for 3 s
/// after the keyboard's last use).
pub const USE_REPORT_INTERVAL: f64 = 0.5;

/// What became of a key event ([`KeyRoute::key`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Routed {
    /// It reached the statistics and the cat (wake the pacer).
    pub reached: bool,
    /// The cat's keyboard changed shape with it (draw the next frame now, whole).
    pub relayout: bool,
}

/// The person's keys from the keyboard on: through the password gate to the statistics and the
/// cat; and the password watcher's messages.
pub struct KeyRoute {
    gate: KeyGate,
    stats: StatsTracker,
    detection: Option<Detection>,
    /// The watcher's last word: a password field has the focus.
    watched: bool,
    /// The synchronous check's last word ([`KeyRoute::check_focus`]), until the watcher's next.
    checked: bool,
    /// The session is locked ([`KeyRoute::set_locked`]).
    locked: bool,
    /// The keyboard's shape the cat has.
    layout: PhysicalLayout,
    /// When the keyboard's use in a password field was last reported to the cat.
    used_at: f64,
    /// How long the gate stays shut after a field loses the focus.
    exit_hold: f64,
    /// A field had the focus at the last change (the watcher's or the check's word).
    field: bool,
    /// The gate is held shut until then (the cat's time), a field having lost the focus; `None`
    /// when it isn't held.
    held_until: Option<f64>,
}

impl KeyRoute {
    /// Keys counted in `stats` (the statistics file's, saved by the loop), for a cat whose
    /// keyboard is `layout`.
    pub fn new(stats: StatsTracker, layout: PhysicalLayout) -> KeyRoute {
        KeyRoute {
            gate: KeyGate::new(),
            stats,
            detection: None,
            watched: false,
            checked: false,
            locked: false,
            layout,
            used_at: f64::NEG_INFINITY,
            exit_hold: 0.0,
            field: false,
            held_until: None,
        }
    }

    /// The gate stays shut `seconds` after a password field loses the focus (Windows:
    /// [`EXIT_HOLD`]), and opens at [`KeyRoute::settle`] after that. None by default: the gate
    /// opens as the field loses the focus.
    pub fn with_exit_hold(mut self, seconds: f64) -> KeyRoute {
        self.exit_hold = seconds;
        self
    }

    /// Readies `keyboard` for the OS's next keys: while the gate is shut (a password field, the
    /// lock) they neither tell its shape nor make text (`Keyboard::set_gated`). Call before
    /// handing it keys.
    pub fn ready<T: Translator>(&self, keyboard: &mut Keyboard<T>) {
        keyboard.set_gated(self.is_focused());
    }

    /// A key event at its time, made by a keyboard of shape `layout`: through the gate, then the
    /// cat's keyboard takes that shape if it changed, then the statistics (on `day`) and the cat
    /// (its text goes with it, and is dropped there). In a password field it goes no further than
    /// the gate (no shape either), and the cat hears only that the keyboard is in use.
    pub fn key(
        &mut self,
        e: KeyEvent,
        layout: PhysicalLayout,
        day: LocalDay,
        cat: &mut CatDriver,
    ) -> Routed {
        let t = e.time;
        if self.gate.admit(&e) == Admit::Drop {
            if self.gate.is_focused()
                && (t - self.used_at >= USE_REPORT_INTERVAL || t < self.used_at)
            {
                self.used_at = t;
                cat.receive(
                    &ActivityReport {
                        since_any_input: 0.0,
                        since_keyboard: 0.0,
                    },
                    t,
                );
            }
            return Routed {
                reached: false,
                relayout: false,
            };
        }
        let relayout = layout != self.layout;
        if relayout {
            self.layout = layout;
            cat.set_physical_layout(layout);
            cat.invalidate();
        }
        self.stats.record_key(&e, day, t);
        cat.handle_key(e, t);
        Routed {
            reached: true,
            relayout,
        }
    }

    /// A message from the password watcher at the cat's time `t`. Whether the cat was told
    /// something (draw a frame now): a field took or lost the focus, or a watcher that can no
    /// longer tell let it go. The watcher's word replaces the synchronous check's.
    pub fn focus_message(&mut self, message: FocusMessage, t: f64, cat: &mut CatDriver) -> bool {
        match message {
            FocusMessage::Detection(detection) => {
                self.detection = Some(detection);
                if detection != Detection::Unavailable {
                    return false;
                }
                self.watched = false;
                self.apply(t, cat)
            }
            FocusMessage::PasswordFocused(on) => {
                self.watched = on;
                self.checked = false;
                self.apply(t, cat)
            }
        }
    }

    /// Before a loop turn's key-downs (Windows): `query` says at once whether the focused window
    /// is a password field the OS can tell synchronously (a Win32 `ES_PASSWORD` edit,
    /// [`is_password_edit`]), which the watcher's event may not have said yet (it comes some
    /// milliseconds after the focus). It is asked only while the watcher hasn't said a field
    /// has the focus. A field counts as focused while either says so, until the watcher's next
    /// message. Whether the cat was told something (draw a frame now).
    pub fn check_focus(
        &mut self,
        query: impl FnOnce() -> bool,
        t: f64,
        cat: &mut CatDriver,
    ) -> bool {
        if self.watched {
            return false;
        }
        self.checked = query();
        self.apply(t, cat)
    }

    /// The session was locked (`true`) or unlocked at the cat's time `t`: while locked the gate
    /// is shut as for a password field (every key dropped, the held ones let go, the eyes
    /// covered); the unlock opens it unless a password field has the focus. Whether the cat was
    /// told something (draw a frame now).
    pub fn set_locked(&mut self, on: bool, t: f64, cat: &mut CatDriver) -> bool {
        self.locked = on;
        self.apply(t, cat)
    }

    /// Whether the session is locked.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// The gate shut while a password field has the focus (the watcher's or the check's word) or
    /// the session is locked, and for the exit hold after a field loses the focus.
    fn apply(&mut self, t: f64, cat: &mut CatDriver) -> bool {
        let field = self.watched || self.checked;
        if self.field && !field && self.exit_hold > 0.0 {
            self.held_until = Some(t + self.exit_hold);
        }
        self.field = field;
        if self.held_until.is_some_and(|until| t >= until) {
            self.held_until = None;
        }
        let held = self.held_until.is_some();
        self.focus(field || self.locked || held, t, cat)
    }

    /// At the cat's time `t`: the exit hold ends if its time has come, opening the gate unless a
    /// field has the focus again or the session is locked. Whether the cat was told something
    /// (draw a frame now).
    pub fn settle(&mut self, t: f64, cat: &mut CatDriver) -> bool {
        self.held_until.is_some_and(|until| t >= until) && self.apply(t, cat)
    }

    /// When the exit hold ends ([`KeyRoute::settle`]), if the gate is held: the loop wakes then.
    pub fn hold_deadline(&self) -> Option<f64> {
        self.held_until
    }

    /// The gate's focus change, applied in its order: the held keys' releases to the cat, then
    /// the Secure Input change.
    fn focus(&mut self, on: bool, t: f64, cat: &mut CatDriver) -> bool {
        let change = self.gate.password_focused(on, t);
        let Some(secure) = change.secure else {
            return false;
        };
        for e in change.releases {
            cat.handle_key(e, t);
        }
        cat.receive(&secure, t);
        self.used_at = f64::NEG_INFINITY;
        true
    }

    /// Whether the watcher can tell; `None` until it has said.
    pub fn detection(&self) -> Option<Detection> {
        self.detection
    }

    /// Whether the gate is shut: a password field has the focus, or the session is locked.
    pub fn is_focused(&self) -> bool {
        self.gate.is_focused()
    }

    pub fn stats(&self) -> &StatsTracker {
        &self.stats
    }

    /// The statistics, for the loop's typing-speed samples.
    pub fn stats_mut(&mut self) -> &mut StatsTracker {
        &mut self.stats
    }
}
