//! The key flow: the OS's keys, in the order they came, through the keyboard and the password
//! gate to the statistics and the cat, with the password and lock watchers' messages between
//! them. [`KeyFlow`] is the app's: the loop (`app/mod.rs`) only hands it the OS's keys and messages
//! and the cat, and acts on what it says ([`Flowed`]), so the tests drive the same code without a
//! window.
//!
//! - **Linux:** each key comes as one of the loop's events ([`KeyFlow::key`]), through the same
//!   channel as the watchers' messages.
//! - **Windows:** Raw Input's records wait in the window procedure's queue for the loop's turn
//!   ([`RawQueue`], [`KeyFlow::turn`]), and the session's lock comes in that queue too.
//!
//! **The order** (privacy, spec §2 and §4; the final review's Important 1):
//! 1. A watcher's message (a password field's focus, the lock) can arrive while keys older than
//!    it still wait in the queue: on Windows the message is a posted message, which Windows hands
//!    the loop before the input still pending. Those keys may be the field's (its last ones as
//!    it loses the focus: an auto-typed password and its Tab) or typed into it before the watcher
//!    said so. So they are taken with the gate shut if it is shut on either side of the message:
//!    after a message that shuts it, before one that may open it ([`KeyFlow::focus_message`]).
//! 2. Keys behind the message in Windows' own queue come in the next turns: a field losing the
//!    focus opens the gate only [`crate::secure::EXIT_HOLD`] later (`KeyRoute::with_exit_hold`;
//!    [`KeyFlow::turn`] wakes the loop for it). Linux's keys and messages come through one
//!    channel, in the order they were sent: no hold.
//! 3. Windows' lock and session changes come in the queue, in their order: the keys before one
//!    reach the gate before it changes.
//! 4. While the gate is shut the keyboard makes no text (`Keyboard::set_gated`).
//!
//! **The hide shortcut** (Linux; Windows registers it with the OS): [`KeyFlow`] looks at each key
//! down's code and the modifiers held before the gate, so the chord works in a password field and
//! at the lock screen; it only says to toggle the cat ([`Flowed::hotkey`]), the keys themselves go
//! on through the gate unchanged. It is matched on key codes, never on text, and a held chord's
//! auto-repeats are not key downs of their own. While the person records a new shortcut
//! ([`KeyFlow::set_recording`]) the chord is taken from keys that passed the gate only
//! ([`Flowed::chord`]), so nothing typed in a password field is ever offered as one.
//!
//! The probe's flow ([`KeyFlow::counting`]) reads every key and message the same way, in the
//! same order, but only counts them ([`Counts`]): its cat isn't told.

use crate::keys::windows::{Input, RI_KEY_BREAK, RawKeys, WinKey, turn_events};
use crate::keys::{Keyboard, Press, Translator};
use crate::secure::{FocusMessage, KeyRoute};
use catav_core::input::key_event::{KeyEvent, KeyEventKind, ModifierSet};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::math::min;
use catav_core::stats::LocalDay;
use catav_shell::driver::CatDriver;
use catav_shell::shortcut::Shortcut;

/// What the flow did, for the loop to act on.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Flowed {
    /// The person pressed a key (Windows: a key went down): the keyboard's last use, for the
    /// senses' idle time.
    pub pressed: bool,
    /// How many key events reached the statistics and the cat (wake the pacer; the statistics
    /// to save).
    pub reached: usize,
    /// Draw the next frame now: the cat was told of a password field or the lock, or its
    /// keyboard changed shape.
    pub redraw: bool,
    /// When the loop must wake for the keys, on the cat's clock ([`KeyFlow::turn`] only).
    pub wake: Option<f64>,
    /// The hide shortcut was pressed (its first press, not a repeat): show or hide the cat.
    pub hotkey: bool,
    /// While recording a shortcut: a key went down that passed the gate, with the modifiers
    /// held, for the recorder ([`catav_shell::shortcut::record`]).
    pub chord: Option<(ModifierSet, KeyCode)>,
}

/// What the probe's flow counted instead of telling its cat: how many, never which.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Counts {
    /// Key events read.
    pub keys: u64,
    /// Password fields taking or losing the focus.
    pub password_changes: u64,
    /// The session locking or unlocking.
    pub lock_changes: u64,
}

/// The keyboard and the password gate, fed in order.
pub struct KeyFlow<T: Translator> {
    keyboard: Keyboard<T>,
    route: KeyRoute,
    /// The probe's: keys and the watchers' focus and lock changes only counted.
    counts: Option<Counts>,
    /// The hide shortcut this flow matches (Linux's; Windows' is registered with the OS).
    shortcut: Option<Shortcut>,
    /// A new shortcut is being recorded: the shortcut isn't matched, the chord is offered.
    recording: bool,
}

impl<T: Translator> KeyFlow<T> {
    /// The app's flow: keys from `keyboard` through `route` to the statistics and the cat.
    pub fn new(keyboard: Keyboard<T>, route: KeyRoute) -> KeyFlow<T> {
        KeyFlow {
            keyboard,
            route,
            counts: None,
            shortcut: None,
            recording: false,
        }
    }

    /// The probe's flow: every key made into the cat's event and every message read as in the
    /// app's, then only counted; the watchers' detection still goes to `route` (the probe and the
    /// tray say it).
    pub fn counting(keyboard: Keyboard<T>, route: KeyRoute) -> KeyFlow<T> {
        KeyFlow {
            keyboard,
            route,
            counts: Some(Counts::default()),
            shortcut: None,
            recording: false,
        }
    }

    /// The hide shortcut to match from now on (`None`: none; Windows' flow never has one).
    pub fn set_shortcut(&mut self, shortcut: Option<Shortcut>) {
        self.shortcut = shortcut;
    }

    /// Whether a new shortcut is being recorded: no shortcut is matched meanwhile, and the next
    /// key down that passes the gate comes back as [`Flowed::chord`].
    pub fn set_recording(&mut self, on: bool) {
        self.recording = on;
    }

    pub fn keyboard(&self) -> &Keyboard<T> {
        &self.keyboard
    }

    pub fn keyboard_mut(&mut self) -> &mut Keyboard<T> {
        &mut self.keyboard
    }

    pub fn route(&self) -> &KeyRoute {
        &self.route
    }

    /// The route, for the loop's typing-speed samples.
    pub fn route_mut(&mut self) -> &mut KeyRoute {
        &mut self.route
    }

    /// The probe's counts (`None` for the app's flow).
    pub fn counts(&self) -> Option<Counts> {
        self.counts
    }

    /// One key at `t`, as Linux's reader sends it (evdev's code and press): the gate as it is at
    /// `t`, the keyboard readied for it, the key made into the cat's event, then through the gate
    /// (`day`: today, for the statistics).
    pub fn key(
        &mut self,
        key: T::Key,
        press: Press,
        t: f64,
        cat: &mut CatDriver,
        day: fn() -> LocalDay,
    ) -> Flowed {
        let mut out = Flowed {
            pressed: true,
            redraw: self.route.settle(t, cat),
            ..Flowed::default()
        };
        self.route.ready(&mut self.keyboard);
        if let Some(e) = self.keyboard.key(key, press, t) {
            self.deliver(e, cat, day, &mut out);
        }
        out
    }

    /// The loop's turn at `t`: the gate's exit hold ended if its time has come, then the keys
    /// `queue` holds, taken in order; and when the loop must wake for them (a held-back key, the
    /// hold's end).
    pub fn turn<Q: KeyQueue<T>>(
        &mut self,
        queue: &mut Q,
        t: f64,
        cat: &mut CatDriver,
        day: fn() -> LocalDay,
    ) -> Flowed {
        let mut out = Flowed {
            redraw: self.route.settle(t, cat),
            ..Flowed::default()
        };
        queue.take(self, t, cat, day, &mut out);
        out.wake = match (queue.deadline(), self.route.hold_deadline()) {
            (Some(a), Some(b)) => Some(min(a, b)),
            (a, b) => a.or(b),
        };
        out
    }

    /// A message from the password watcher at `t`, with the keys `queue` holds after or before
    /// it (the order's rule 1). The probe's: a field's focus only counted.
    pub fn focus_message<Q: KeyQueue<T>>(
        &mut self,
        message: FocusMessage,
        queue: &mut Q,
        t: f64,
        cat: &mut CatDriver,
        day: fn() -> LocalDay,
    ) -> Flowed {
        self.change(queue, t, cat, day, |flow, cat| {
            match (message, &mut flow.counts) {
                (FocusMessage::PasswordFocused(_), Some(counts)) => {
                    counts.password_changes += 1;
                    false
                }
                // The detection is the tray's and the probe's to say.
                _ => flow.route.focus_message(message, t, cat),
            }
        })
    }

    /// The session locked (`true`) or unlocked at `t`, as the Linux lock watcher says, with the
    /// keys `queue` holds after or before it (the order's rule 1).
    pub fn lock_message<Q: KeyQueue<T>>(
        &mut self,
        on: bool,
        queue: &mut Q,
        t: f64,
        cat: &mut CatDriver,
        day: fn() -> LocalDay,
    ) -> Flowed {
        self.change(queue, t, cat, day, |flow, cat| flow.lock(on, t, cat))
    }

    /// A watcher's message at `t` (`apply`: whether the cat was told) and the keys `queue` holds,
    /// taken with the gate shut if it is shut before or after the message. Shut now (an exit
    /// hold that has run out ended first): the keys first (a field losing the focus: its last
    /// keys meet the gate still shut). Open now: the message first (a field taking the focus:
    /// keys typed into it before the watcher said so meet the gate shut).
    fn change<Q: KeyQueue<T>>(
        &mut self,
        queue: &mut Q,
        t: f64,
        cat: &mut CatDriver,
        day: fn() -> LocalDay,
        apply: impl FnOnce(&mut Self, &mut CatDriver) -> bool,
    ) -> Flowed {
        let mut out = Flowed {
            redraw: self.route.settle(t, cat),
            ..Flowed::default()
        };
        if self.route.is_focused() {
            queue.take(self, t, cat, day, &mut out);
            out.redraw |= apply(self, cat);
        } else {
            out.redraw |= apply(self, cat);
            queue.take(self, t, cat, day, &mut out);
        }
        out
    }

    /// The lock applied to the gate (the probe's: counted). Whether the cat was told.
    fn lock(&mut self, on: bool, t: f64, cat: &mut CatDriver) -> bool {
        match &mut self.counts {
            Some(counts) => {
                counts.lock_changes += 1;
                false
            }
            None => self.route.set_locked(on, t, cat),
        }
    }

    /// Windows' synchronous check before a turn's key-downs (not the probe's: its cat isn't
    /// told). Whether the cat was told.
    fn check_focus(&mut self, query: impl FnOnce() -> bool, t: f64, cat: &mut CatDriver) -> bool {
        self.counts.is_none() && self.route.check_focus(query, t, cat)
    }

    /// A key event through the gate to the statistics and the cat ([`KeyRoute::key`]), with
    /// the keyboard's shape; the probe's only counted.
    fn deliver(
        &mut self,
        e: KeyEvent,
        cat: &mut CatDriver,
        day: fn() -> LocalDay,
        out: &mut Flowed,
    ) {
        if let Some(counts) = &mut self.counts {
            counts.keys += 1;
            return;
        }
        // Before the gate: the shortcut works in a password field and at the lock screen. It is
        // matched on the key's code and the modifiers held, and only its first press counts.
        let pressed = e.kind == KeyEventKind::Down && !e.is_repeat;
        if pressed
            && !self.recording
            && self
                .shortcut
                .is_some_and(|s| s.matches(e.modifiers, e.code))
        {
            out.hotkey = true;
        }
        let (held, code) = (e.modifiers, e.code);
        let routed = self.route.key(e, self.keyboard.layout(), day(), cat);
        out.redraw |= routed.relayout;
        out.reached += usize::from(routed.reached);
        // Recording: a chord from a key that reached the cat, so never one from the gate's.
        if pressed && self.recording && routed.reached {
            out.chord.get_or_insert((held, code));
        }
    }
}

/// Keys the OS queues for the loop's turn: Windows' Raw Input ([`RawQueue`]). Linux's come one at
/// a time as the loop's events ([`KeyFlow::key`]): nothing waits, `()`.
pub trait KeyQueue<T: Translator> {
    /// Takes the keys queued since the last call into `flow` at `t`, in order.
    fn take(
        &mut self,
        flow: &mut KeyFlow<T>,
        t: f64,
        cat: &mut CatDriver,
        day: fn() -> LocalDay,
        out: &mut Flowed,
    );

    /// When the loop must wake for a key held back (the cat's clock).
    fn deadline(&self) -> Option<f64>;
}

impl<T: Translator> KeyQueue<T> for () {
    fn take(
        &mut self,
        _: &mut KeyFlow<T>,
        _: f64,
        _: &mut CatDriver,
        _: fn() -> LocalDay,
        _: &mut Flowed,
    ) {
    }

    fn deadline(&self) -> Option<f64> {
        None
    }
}

/// What a Windows turn asks of the OS: the app's is `keys::windows::Win32Input`; tests stand in
/// for it.
pub trait WinOs {
    /// The records and session changes the window procedure queued since the last call, oldest
    /// first.
    fn take_input(&mut self) -> Vec<Input>;
    /// Whether the foreground keyboard layout has AltGr.
    fn layout_has_altgr(&mut self) -> bool;
    /// Whether the window with the focus is a Win32 password edit (the synchronous check).
    fn focused_password_edit(&mut self) -> bool;
    /// Whether a held key is physically down now (`None`: the OS can't tell).
    fn physically_down(&mut self, code: KeyCode, key: WinKey) -> Option<bool>;
}

/// Windows' keys: the records the window procedure queued, made into keys by [`RawKeys`].
pub struct RawQueue<O> {
    os: O,
    raw: RawKeys,
}

impl<O> RawQueue<O> {
    pub fn new(os: O) -> RawQueue<O> {
        RawQueue {
            os,
            raw: RawKeys::new(),
        }
    }

    pub fn os_mut(&mut self) -> &mut O {
        &mut self.os
    }
}

impl<O: WinOs> RawQueue<O> {
    /// `records` made into keys, then into the cat's events at `t`: keys whose key-ups were lost
    /// let go before each key-down (`turn_events`).
    fn events<T: Translator<Key = WinKey>>(
        &mut self,
        keyboard: &mut Keyboard<T>,
        records: &[crate::keys::windows::RawKeyboard],
        t: f64,
    ) -> Vec<KeyEvent> {
        let keys = self.raw.turn(records, t);
        let os = &mut self.os;
        turn_events(
            keyboard,
            &keys,
            |code, key| os.physically_down(code, key),
            t,
        )
    }
}

impl<T: Translator<Key = WinKey>, O: WinOs> KeyQueue<T> for RawQueue<O> {
    /// The records queued since the last turn, made into the cat's keys (records first, then a
    /// held-back left Ctrl whose grace has passed, so a right Alt in this turn still finds it);
    /// every key let go at a lock, unlock or session switch, the lock shutting the password gate
    /// until the unlock. The keys before a session change reach the gate before it changes (the
    /// order's rule 3).
    fn take(
        &mut self,
        flow: &mut KeyFlow<T>,
        t: f64,
        cat: &mut CatDriver,
        day: fn() -> LocalDay,
        out: &mut Flowed,
    ) {
        let inputs = self.os.take_input();
        if !inputs.is_empty() {
            self.raw.set_altgr(self.os.layout_has_altgr());
        }
        // Before the turn's key-downs: a Win32 password edit with the focus counts at once,
        // before UI Automation's event says so. Then the keyboard learns its shape only outside
        // a field.
        let downs = inputs
            .iter()
            .any(|input| matches!(input, Input::Record(r) if r.flags & RI_KEY_BREAK == 0));
        if downs {
            out.pressed = true;
            let os = &mut self.os;
            out.redraw |= flow.check_focus(|| os.focused_password_edit(), t, cat);
        }
        flow.route.ready(&mut flow.keyboard);
        let mut records = vec![];
        for input in inputs {
            match input {
                Input::Record(record) => records.push(record),
                Input::Session { locked } => {
                    let mut events = self.events(&mut flow.keyboard, &records, t);
                    records.clear();
                    self.raw.reset();
                    events.extend(flow.keyboard.release_all(t));
                    for e in events {
                        flow.deliver(e, cat, day, out);
                    }
                    if let Some(on) = locked {
                        out.redraw |= flow.lock(on, t, cat);
                        flow.route.ready(&mut flow.keyboard);
                    }
                }
            }
        }
        for e in self.events(&mut flow.keyboard, &records, t) {
            flow.deliver(e, cat, day, out);
        }
    }

    fn deadline(&self) -> Option<f64> {
        self.raw.deadline()
    }
}
