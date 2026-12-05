//! The keyboard on Windows: Raw Input, keyboard only (usage page 1, usage 6), registered for
//! the cat's own window with `RIDEV_INPUTSINK`, so `WM_INPUT` reaches it while other apps have
//! the focus (Microsoft's recommendation over a low-level hook, which Windows removes silently
//! when it is slow). winit registers none of its own (`DeviceEvents::Never`): Raw Input is per
//! process, the last registration wins.
//!
//! - The window procedure ([`on_input`]) reads each record (`GetRawInputData`: the set-1
//!   `MakeCode`, the E0/E1 flags, the break flag, the virtual key) with the message's time and
//!   queues it; the event loop takes the queue each turn ([`take_input`]).
//! - [`RawKeys`] keeps the records that are keys: it drops Pause's E1 prefix, the keyboard's
//!   fake shifts, and Windows' synthetic left Ctrl before AltGr.
//! - [`WinTranslator`] maps the keys through the table and asks `ToUnicodeEx` for their text,
//!   with a key state built from the modifier keys held ([`key_state`]) and the foreground
//!   window's keyboard layout, without touching the layout's dead-key state (flag 4).
//!
//! **AltGr** (Review Focus 1): on a layout with AltGr (German, Polish, Ukrainian…), Windows
//! makes the right Alt into Ctrl+Alt by sending a left Ctrl of its own first. Dropped here,
//! AltGr+Q comes as the right Alt and Q, with the "@" `ToUnicodeEx` types for Ctrl+Alt+Q (the
//! key state makes the right Alt Ctrl+Alt, as Windows does): a typed character, no Ctrl+Q
//! shortcut. Should one slip through, Ctrl+Alt with a character is still typing by the core's
//! desktop rule (`KeyEvent::produces_character_on`).
//!
//! **The rule for the synthetic Ctrl** (only while the foreground layout has AltGr,
//! [`layout_has_altgr`]: on others Windows sends none): a left Ctrl down (set-1 0x1D, no E0, no
//! E1) is held back until the next record; if that is the right Alt going down (E0 38) within
//! [`RawKeys::TICK`] (the two are made together, so in practice in the same tick of
//! `GetMessageTime`), the Ctrl is dropped, and so is the next left Ctrl up while the right Alt
//! is down or within a tick of its release (AltGr's release; later, a left Ctrl up is a real
//! one). The other order (the right Alt, then a left Ctrl down in the same tick) is dropped too.
//! A held-back Ctrl with nothing after it goes through after [`RawKeys::GRACE`]; the loop pushes
//! a turn's records before letting it go, so a right Alt in the same turn still finds it. A
//! Ctrl with the simulated-key bit (0x200 on its scan code, as low-level hooks see it) is
//! dropped as well. A real left Ctrl pressed and released while AltGr is held keeps its down
//! and up. Left as they are: a real left Ctrl and right Alt pressed within a tick of each other
//! on an AltGr layout read as AltGr alone (no Ctrl); whether Raw Input reports the synthetic
//! Ctrl at all (low-level hooks and `WM_KEYDOWN` do) is for a real Windows run to show: if it
//! doesn't, the rule never fires, and AltGr comes as the right Alt alone all the same.
//!
//! **Lost key-ups:** keys released on the secure desktop (Ctrl+Alt+Del, UAC), at the lock
//! screen or in an elevated window never reach Raw Input. Before each key down, the keys the
//! machine holds are checked against `GetAsyncKeyState` ([`turn_events`]) and those up are let
//! go; at a lock, unlock or session switch (`WM_WTSSESSION_CHANGE`) every key is.
//!
//! **Caps Lock:** `GetKeyState(VK_CAPITAL) & 1` is the thread's own key state, which follows
//! the keyboard messages the thread reads; the cat's window never has the focus, so it may not
//! follow. [`CapsTracker`] takes the reading at each Caps Lock press: when it changes, it is the
//! state; when it stands still, the tracker toggles its own, from the reading at start.
//!
//! The pure parts (the records, [`RawKeys`], [`turn_events`], [`key_state`], [`CapsTracker`])
//! build and are tested on every OS; the Win32 calls only on Windows.

use super::{Keyboard, Press, Translator};
use catav_core::input::key_event::KeyEvent;
use catav_core::keyboard::key_code::KeyCode;

/// `RAWKEYBOARD.Flags`: the key went up.
pub const RI_KEY_BREAK: u16 = 1;
/// `RAWKEYBOARD.Flags`: the E0 prefix (extended key).
pub const RI_KEY_E0: u16 = 2;
/// `RAWKEYBOARD.Flags`: the E1 prefix (Pause).
pub const RI_KEY_E1: u16 = 4;

/// Virtual-key codes the keyboard code reads (`winuser.h`).
pub mod vk {
    pub const SHIFT: u16 = 0x10;
    pub const CONTROL: u16 = 0x11;
    pub const MENU: u16 = 0x12;
    pub const PAUSE: u16 = 0x13;
    pub const CAPITAL: u16 = 0x14;
    pub const SNAPSHOT: u16 = 0x2C;
    pub const LWIN: u16 = 0x5B;
    pub const RWIN: u16 = 0x5C;
    pub const LSHIFT: u16 = 0xA0;
    pub const RSHIFT: u16 = 0xA1;
    pub const LCONTROL: u16 = 0xA2;
    pub const RCONTROL: u16 = 0xA3;
    pub const LMENU: u16 = 0xA4;
    pub const RMENU: u16 = 0xA5;
}

/// What the window procedure queued for the event loop, in order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Input {
    /// A keyboard record.
    Record(RawKeyboard),
    /// The session was locked, unlocked or switched (`WM_WTSSESSION_CHANGE`): keys held then are
    /// let go, since their key-ups happen where Raw Input doesn't reach. `locked`: a lock
    /// (`Some(true)`) or an unlock, which shut and open the password gate.
    Session { locked: Option<bool> },
}

/// What the cat reads of a Raw Input keyboard record (`RAWKEYBOARD`), and the message's time
/// (`GetMessageTime`, ms).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RawKeyboard {
    pub make_code: u16,
    pub flags: u16,
    pub vkey: u16,
    pub time: u32,
}

impl RawKeyboard {
    fn up(&self) -> bool {
        self.flags & RI_KEY_BREAK != 0
    }

    fn e0(&self) -> bool {
        self.flags & RI_KEY_E0 != 0
    }

    /// The left Ctrl, as the keyboard sends it (0x1D, no prefix).
    fn left_ctrl(&self) -> bool {
        self.make_code == 0x1D && self.flags & (RI_KEY_E0 | RI_KEY_E1) == 0
    }

    /// The right Alt (E0 38) going down.
    fn right_alt_down(&self) -> bool {
        self.make_code == 0x38 && self.e0() && !self.up()
    }

    fn key(&self) -> (WinKey, Press) {
        let key = WinKey {
            scancode: self.make_code,
            extended: self.e0(),
            vkey: self.vkey,
        };
        (key, if self.up() { Press::Up } else { Press::Down })
    }
}

/// A physical key as Windows names it: its set-1 scan code, the E0 prefix, and the virtual key
/// the layout gave it (for `ToUnicodeEx`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WinKey {
    pub scancode: u16,
    pub extended: bool,
    pub vkey: u16,
}

/// Raw Input's keyboard records → the keys that went down and up: Pause's E1 prefix and the
/// byte after it, the fake shifts (E0 2A, E0 36, and `VK_SHIFT` on a keypad key's code, which
/// Windows sends around the navigation keys and Print Screen), records without a real scan code
/// and Windows' synthetic left Ctrl before AltGr are dropped (the module's rule). Records come
/// with the app's time (seconds) they were taken at, for the held-back Ctrl's grace.
#[derive(Clone, Debug)]
pub struct RawKeys {
    /// The foreground layout has AltGr (the synthetic-Ctrl rule applies only then).
    altgr: bool,
    /// A left Ctrl down held back, and when it was taken.
    pending: Option<(RawKeyboard, f64)>,
    /// A synthetic left Ctrl went down: the next left Ctrl up is its, while the right Alt is
    /// down (`Some(None)`) or within a tick of its release (`Some(Some(time))`).
    synthetic: Option<Option<u32>>,
    /// A real left Ctrl went down while AltGr was held: the next left Ctrl up, while AltGr is
    /// still held, is that one's.
    real_ctrl: bool,
    /// The last record was the right Alt going down, at this message time.
    right_alt: Option<u32>,
    /// The last record was an E1 prefix: the next is the rest of Pause (or Break).
    e1: bool,
}

impl Default for RawKeys {
    fn default() -> RawKeys {
        RawKeys {
            altgr: true,
            pending: None,
            synthetic: None,
            real_ctrl: false,
            right_alt: None,
            e1: false,
        }
    }
}

impl RawKeys {
    /// How far apart (message time, ms) Windows' synthetic left Ctrl and the right Alt may be:
    /// the same tick of the system clock, or the next one.
    pub const TICK: u32 = 20;
    /// How long a held-back left Ctrl with nothing after it waits (seconds).
    pub const GRACE: f64 = 0.02;

    /// For a layout with AltGr (until [`RawKeys::set_altgr`] says otherwise).
    pub fn new() -> RawKeys {
        RawKeys::default()
    }

    /// Whether the foreground keyboard layout has AltGr: on one without, Windows sends no
    /// synthetic Ctrl, and a left Ctrl and right Alt pressed together are both kept.
    pub fn set_altgr(&mut self, on: bool) {
        self.altgr = on;
    }

    /// Forgets the keys in flight (a held-back Ctrl, AltGr's): the session changed.
    pub fn reset(&mut self) {
        *self = RawKeys {
            altgr: self.altgr,
            ..RawKeys::default()
        };
    }

    /// One loop turn's records, taken at `now`: each pushed in order, then a held-back left Ctrl
    /// whose grace has passed let go (after the records, so a right Alt among them still finds
    /// it).
    pub fn turn(&mut self, records: &[RawKeyboard], now: f64) -> Vec<(WinKey, Press)> {
        let mut out = vec![];
        for r in records {
            out.extend(self.push(*r, now));
        }
        out.extend(self.flush(now));
        out
    }

    /// A left Ctrl down let through (not the synthetic one).
    fn let_through(&mut self, ctrl: RawKeyboard, out: &mut Vec<(WinKey, Press)>) {
        if self.synthetic == Some(None) {
            self.real_ctrl = true;
        }
        out.push(ctrl.key());
    }

    /// The record `raw`, taken at `now`: the keys it lets go, in order (a held-back left Ctrl
    /// first).
    pub fn push(&mut self, raw: RawKeyboard, now: f64) -> Vec<(WinKey, Press)> {
        let mut out = vec![];
        let right_alt = self.right_alt.take();
        if let Some((ctrl, _)) = self.pending.take() {
            if raw.right_alt_down() && raw.time.wrapping_sub(ctrl.time) <= Self::TICK {
                self.synthetic = Some(None);
            } else {
                self.let_through(ctrl, &mut out);
            }
        }
        if self.e1 {
            self.e1 = false;
            return out;
        }
        if raw.flags & RI_KEY_E1 != 0 {
            self.e1 = true;
            return out;
        }
        if !Self::is_key(&raw) {
            return out;
        }
        if raw.left_ctrl() && !raw.up() {
            if !self.altgr {
                self.let_through(raw, &mut out);
            } else if right_alt.is_some_and(|t| raw.time.wrapping_sub(t) <= Self::TICK) {
                self.synthetic = Some(None);
            } else {
                self.pending = Some((raw, now));
            }
            return out;
        }
        if raw.left_ctrl() && raw.up() {
            match self.synthetic {
                // A real left Ctrl went down while AltGr was held: this is its up.
                Some(None) if self.real_ctrl => self.real_ctrl = false,
                Some(up) => {
                    self.synthetic = None;
                    self.real_ctrl = false;
                    if up.is_none_or(|t| raw.time.wrapping_sub(t) <= Self::TICK) {
                        return out;
                    }
                }
                None => {}
            }
        }
        // AltGr's release: its Ctrl's comes with it, or never.
        if raw.make_code == 0x38 && raw.e0() && raw.up() && self.synthetic == Some(None) {
            self.synthetic = Some(Some(raw.time));
        }
        if raw.right_alt_down() {
            self.right_alt = Some(raw.time);
        }
        out.push(raw.key());
        out
    }

    /// At `now`: the held-back left Ctrl if its grace has passed.
    pub fn flush(&mut self, now: f64) -> Vec<(WinKey, Press)> {
        let mut out = vec![];
        if let Some((ctrl, at)) = self.pending
            && now >= at + Self::GRACE
        {
            self.pending = None;
            self.let_through(ctrl, &mut out);
        }
        out
    }

    /// When the held-back left Ctrl is due, if there is one: the event loop wakes then.
    pub fn deadline(&self) -> Option<f64> {
        self.pending.map(|(_, at)| at + Self::GRACE)
    }

    /// Whether `raw` is a key: not a fake shift, a simulated or overrun code, or none.
    fn is_key(raw: &RawKeyboard) -> bool {
        let code = raw.make_code;
        if code == 0 || code == 0xFF || code & 0x200 != 0 || code > 0x7F {
            return false;
        }
        if raw.e0() && (code == 0x2A || code == 0x36) {
            return false;
        }
        if raw.vkey == vk::SHIFT && code != 0x2A && code != 0x36 {
            return false;
        }
        true
    }
}

/// The cat's events for one loop turn's keys (`RawKeys`' output, in order) on `keyboard`.
/// Before each key down, the keys held whose key-up was lost are let go
/// ([`Keyboard::release_lost`]): those `is_down` (Windows: `GetAsyncKeyState`) says are up now,
/// unless their key-up comes later in the same turn (a quick release, already queued).
pub fn turn_events<T: Translator<Key = WinKey>>(
    keyboard: &mut Keyboard<T>,
    keys: &[(WinKey, Press)],
    mut is_down: impl FnMut(KeyCode, WinKey) -> Option<bool>,
    time: f64,
) -> Vec<KeyEvent> {
    let mut out = vec![];
    for (i, (key, press)) in keys.iter().enumerate() {
        if *press == Press::Down {
            let queued = |held: WinKey| {
                keys[i + 1..].iter().any(|(k, p)| {
                    *p == Press::Up && (k.scancode, k.extended) == (held.scancode, held.extended)
                })
            };
            out.extend(keyboard.release_lost(
                |code, held| {
                    if queued(held) {
                        None
                    } else {
                        is_down(code, held)
                    }
                },
                time,
            ));
        }
        out.extend(keyboard.key(*key, *press, time));
    }
    out
}

/// The virtual key `GetAsyncKeyState` is asked about for a held key: the modifiers' sided ones
/// (Raw Input's own are the generic `VK_SHIFT`, `VK_CONTROL`, `VK_MENU`), else the key's own;
/// `None` for a key without one.
pub fn async_vk(code: KeyCode, key: WinKey) -> Option<u16> {
    Some(match code {
        KeyCode::LEFT_SHIFT => vk::LSHIFT,
        KeyCode::RIGHT_SHIFT => vk::RSHIFT,
        KeyCode::CONTROL => vk::LCONTROL,
        KeyCode::RIGHT_CONTROL => vk::RCONTROL,
        KeyCode::OPTION => vk::LMENU,
        KeyCode::RIGHT_OPTION => vk::RMENU,
        KeyCode::COMMAND => vk::LWIN,
        KeyCode::RIGHT_COMMAND => vk::RWIN,
        _ if (1..=0xFE).contains(&key.vkey) => key.vkey,
        _ => return None,
    })
}

/// The key state `ToUnicodeEx` is asked with for the key `vkey`, with the cat's modifier keys
/// `held` and Caps Lock `caps`, and whether the key may type text. The right Alt is Ctrl+Alt,
/// as Windows makes it on layouts with AltGr (on a layout without, Ctrl+Alt+key types nothing,
/// as the right Alt alone wouldn't); Alt without Ctrl types no text (Windows sends Alt+key as a
/// menu key, `WM_SYSCHAR`).
pub fn key_state(held: &[KeyCode], caps: bool, vkey: u16) -> ([u8; 256], bool) {
    let mut state = [0u8; 256];
    for code in held {
        let keys: &[u16] = match *code {
            KeyCode::LEFT_SHIFT => &[vk::SHIFT, vk::LSHIFT],
            KeyCode::RIGHT_SHIFT => &[vk::SHIFT, vk::RSHIFT],
            KeyCode::CONTROL => &[vk::CONTROL, vk::LCONTROL],
            KeyCode::RIGHT_CONTROL => &[vk::CONTROL, vk::RCONTROL],
            KeyCode::OPTION => &[vk::MENU, vk::LMENU],
            KeyCode::RIGHT_OPTION => &[vk::CONTROL, vk::LCONTROL, vk::MENU, vk::RMENU],
            KeyCode::COMMAND => &[vk::LWIN],
            KeyCode::RIGHT_COMMAND => &[vk::RWIN],
            _ => &[],
        };
        for v in keys {
            state[usize::from(*v)] |= 0x80;
        }
    }
    if vkey != 0 && vkey < 0x100 {
        state[usize::from(vkey)] |= 0x80;
    }
    if caps {
        state[usize::from(vk::CAPITAL)] |= 1;
    }
    let alt = state[usize::from(vk::MENU)] & 0x80 != 0;
    let ctrl = state[usize::from(vk::CONTROL)] & 0x80 != 0;
    (state, !alt || ctrl)
}

/// Caps Lock's state on Windows, from `GetKeyState(VK_CAPITAL) & 1` read at start and at each
/// press of its key (the module's note): the reading when it moves, else the tracker's own
/// toggle.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CapsTracker {
    on: bool,
    /// The last reading.
    read: bool,
}

impl CapsTracker {
    /// From the reading at start.
    pub fn new(read: bool) -> CapsTracker {
        CapsTracker { on: read, read }
    }

    pub fn on(&self) -> bool {
        self.on
    }

    /// Caps Lock was pressed, and the OS now reads `read`: the new state.
    pub fn pressed(&mut self, read: bool) -> bool {
        self.on = if read != self.read { read } else { !self.on };
        self.read = read;
        self.on
    }
}

#[cfg(windows)]
pub use os::*;

#[cfg(windows)]
mod os {
    use super::{CapsTracker, Input, RawKeyboard, WinKey, async_vk, key_state};
    use crate::keys::table::{self, ISO_SCANCODE};
    use crate::keys::{LabelSource, Press, Translator};
    use catav_core::keyboard::key_code::KeyCode;
    use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::System::RemoteDesktop::{
        NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, GetKeyState, GetKeyboardLayout, HKL, MAPVK_VSC_TO_VK_EX,
        MapVirtualKeyExW, ToUnicodeEx, VK_CAPITAL,
    };
    use windows::Win32::UI::Input::{
        GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
        RIDEV_INPUTSINK, RIM_TYPEKEYBOARD, RegisterRawInputDevices,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetMessageTime, GetWindowThreadProcessId, WTS_CONSOLE_CONNECT,
        WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT, WTS_REMOTE_DISCONNECT, WTS_SESSION_LOCK,
        WTS_SESSION_UNLOCK,
    };

    /// The records between the window procedure and the event loop's turn: at most this many
    /// (the loop takes them every turn; a stalled loop drops the newest, never blocks).
    const QUEUE_MAX: usize = 256;

    thread_local! {
        static QUEUE: RefCell<Vec<Input>> = const { RefCell::new(Vec::new()) };
        /// Whether each keyboard layout seen has AltGr.
        static ALTGR: RefCell<HashMap<usize, bool>> = RefCell::new(HashMap::new());
    }

    fn queue(input: Input) {
        QUEUE.with(|q| {
            if let Ok(mut q) = q.try_borrow_mut()
                && q.len() < QUEUE_MAX
            {
                q.push(input);
            }
        });
    }

    /// Asks for the keyboard's Raw Input at `hwnd`, the cat's window, in the background too, and
    /// for the session's lock, unlock and switch notifications (best effort).
    pub fn register(hwnd: HWND) -> Result<(), String> {
        let device = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        // SAFETY: one device, sized as the API wants; `hwnd` is our own live window.
        unsafe { RegisterRawInputDevices(&[device], std::mem::size_of::<RAWINPUTDEVICE>() as u32) }
            .map_err(|e| format!("RegisterRawInputDevices: {e}"))?;
        // SAFETY: our own live window; undone by `unregister` before it is destroyed.
        let _ = unsafe { WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) };
        Ok(())
    }

    /// Before the cat's window is destroyed: no more session notifications.
    pub fn unregister(hwnd: HWND) {
        // SAFETY: our own window, still alive; a window never registered just fails.
        let _ = unsafe { WTSUnRegisterSessionNotification(hwnd) };
    }

    /// `WM_WTSSESSION_CHANGE` at the cat's window (its `wParam`): a lock, an unlock, or the
    /// console or a remote connection switching sessions.
    pub fn on_session_change(wparam: WPARAM) {
        let change = wparam.0 as u32;
        let locked = match change {
            WTS_SESSION_LOCK => Some(true),
            WTS_SESSION_UNLOCK => Some(false),
            _ => None,
        };
        if locked.is_some()
            || [
                WTS_CONSOLE_CONNECT,
                WTS_CONSOLE_DISCONNECT,
                WTS_REMOTE_CONNECT,
                WTS_REMOTE_DISCONNECT,
            ]
            .contains(&change)
        {
            queue(Input::Session { locked });
        }
    }

    /// Whether the key held (`code`, `key`) is physically down now (`GetAsyncKeyState`), for
    /// `turn_events`; `None` for a key without a virtual key.
    pub fn physically_down(code: KeyCode, key: WinKey) -> Option<bool> {
        let vkey = async_vk(code, key)?;
        // SAFETY: reads a key's state; no pointers.
        Some(unsafe { GetAsyncKeyState(i32::from(vkey)) } as u16 & 0x8000 != 0)
    }

    /// The foreground window's keyboard layout.
    pub fn foreground_layout() -> HKL {
        // SAFETY: plain queries; the foreground window may be none (layout 0 = ours).
        unsafe {
            let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
            GetKeyboardLayout(thread)
        }
    }

    /// Whether the foreground keyboard layout has AltGr: whether Ctrl+Alt types a character on
    /// any of its letter, digit or punctuation keys (asked once a layout, then remembered).
    /// Windows sends its synthetic Ctrl for layouts flagged `KLLF_ALTGR`, which are those.
    pub fn layout_has_altgr() -> bool {
        let layout = foreground_layout();
        let id = layout.0 as usize;
        if let Some(known) = ALTGR.with(|m| m.borrow().get(&id).copied()) {
            return known;
        }
        let keys = (0x30..=0x5Au16).chain(0xBA..=0xC0).chain(0xDB..=0xE2);
        let has = keys.into_iter().any(|vkey| {
            let (state, _) = key_state(&[KeyCode::RIGHT_OPTION], false, vkey);
            let mut buffer = [0u16; 8];
            // SAFETY: the key state and buffer are ours; flag 4 leaves the layout's dead-key
            // state alone.
            let n =
                unsafe { ToUnicodeEx(u32::from(vkey), 0, &state, &mut buffer, 4, Some(layout)) };
            n != 0 && buffer[0] >= 0x20
        });
        ALTGR.with(|m| {
            m.borrow_mut().insert(id, has);
        });
        has
    }

    /// `WM_INPUT` at the cat's window (its `lParam`): queues a keyboard record with the
    /// message's time. The window procedure then hands the message to `DefWindowProcW`.
    pub fn on_input(lparam: LPARAM) {
        let mut raw = RAWINPUT::default();
        let mut size = std::mem::size_of::<RAWINPUT>() as u32;
        // SAFETY: `lParam` is the message's HRAWINPUT; the buffer is a RAWINPUT of `size`
        // bytes, enough for a keyboard record (larger ones fail and are skipped).
        let read = unsafe {
            GetRawInputData(
                HRAWINPUT(lparam.0 as *mut _),
                RID_INPUT,
                Some((&mut raw as *mut RAWINPUT).cast()),
                &mut size,
                std::mem::size_of::<RAWINPUTHEADER>() as u32,
            )
        };
        if read == u32::MAX || read == 0 || raw.header.dwType != RIM_TYPEKEYBOARD.0 {
            return;
        }
        // SAFETY: the header says the union holds a keyboard record.
        let k = unsafe { raw.data.keyboard };
        // SAFETY: the time of the message being handled.
        let time = unsafe { GetMessageTime() } as u32;
        queue(Input::Record(RawKeyboard {
            make_code: k.MakeCode,
            flags: k.Flags,
            vkey: k.VKey,
            time,
        }));
    }

    /// What was queued since the last call, oldest first.
    pub fn take_input() -> Vec<Input> {
        QUEUE.with(|q| {
            q.try_borrow_mut()
                .map(|mut q| std::mem::take(&mut *q))
                .unwrap_or_default()
        })
    }

    /// The Win32 calls a loop turn's keys make ([`crate::flow::RawQueue`]).
    pub struct Win32Input;

    impl crate::flow::WinOs for Win32Input {
        fn take_input(&mut self) -> Vec<Input> {
            take_input()
        }

        fn layout_has_altgr(&mut self) -> bool {
            layout_has_altgr()
        }

        fn focused_password_edit(&mut self) -> bool {
            crate::secure::windows::focused_password_edit()
        }

        fn physically_down(&mut self, code: KeyCode, key: WinKey) -> Option<bool> {
            physically_down(code, key)
        }
    }

    fn caps_read() -> bool {
        // SAFETY: reads a key's state; no pointers.
        unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0 }
    }

    /// The keycap labels in the foreground window's layout: for each key, `ToUnicodeEx` with an
    /// empty key state (no Shift, no dead key pending: flag 4 leaves the layout's own state
    /// alone). It uses no key the person pressed.
    pub struct WinLabels {
        /// The foreground layout the labels were last made for.
        layout: usize,
    }

    impl WinLabels {
        pub fn new() -> WinLabels {
            WinLabels {
                layout: foreground_layout().0 as usize,
            }
        }
    }

    impl Default for WinLabels {
        fn default() -> WinLabels {
            WinLabels::new()
        }
    }

    impl LabelSource for WinLabels {
        fn label(&mut self, code: KeyCode, layout: PhysicalLayout) -> Option<String> {
            let (scancode, extended) = table::to_scancode(code, layout)?;
            let hkl = foreground_layout();
            let scancode = u32::from(scancode) | if extended { 0xE000 } else { 0 };
            // SAFETY: a plain query.
            let vkey = unsafe { MapVirtualKeyExW(scancode, MAPVK_VSC_TO_VK_EX, Some(hkl)) };
            if vkey == 0 {
                return None;
            }
            let state = [0u8; 256];
            let mut buffer = [0u16; 8];
            // SAFETY: the key state and buffer are ours; flag 4 leaves the layout's dead-key
            // state alone.
            let n = unsafe { ToUnicodeEx(vkey, scancode, &state, &mut buffer, 4, Some(hkl)) };
            // Zero: nothing; negative: a dead key, which types nothing yet.
            match usize::try_from(n) {
                Ok(n) if n > 0 => Some(String::from_utf16_lossy(&buffer[..n.min(buffer.len())])),
                _ => None,
            }
        }

        fn changed(&mut self) -> bool {
            let now = foreground_layout().0 as usize;
            std::mem::replace(&mut self.layout, now) != now
        }
    }

    /// Windows' keys: the table for the cat's key, `ToUnicodeEx` for the text.
    pub struct WinTranslator {
        caps: CapsTracker,
    }

    impl WinTranslator {
        pub fn new() -> WinTranslator {
            WinTranslator {
                caps: CapsTracker::new(caps_read()),
            }
        }

        /// Where the text comes from, for the probe's log.
        pub fn source(&self) -> &'static str {
            "the foreground window's layout (ToUnicodeEx)"
        }
    }

    impl Default for WinTranslator {
        fn default() -> WinTranslator {
            WinTranslator::new()
        }
    }

    impl Translator for WinTranslator {
        type Key = WinKey;

        fn code(&self, key: WinKey, layout: PhysicalLayout) -> Option<KeyCode> {
            table::from_scancode(key.scancode, key.extended, layout)
        }

        fn is_iso_key(&self, key: WinKey) -> bool {
            key.scancode == ISO_SCANCODE && !key.extended
        }

        fn translate(&mut self, key: WinKey, press: Press, held: &[KeyCode], text: bool) -> String {
            let code = table::from_scancode(key.scancode, key.extended, PhysicalLayout::PcAnsi);
            if code == Some(KeyCode::CAPS_LOCK) && press == Press::Down {
                self.caps.pressed(caps_read());
            }
            if !text || press == Press::Up || code.is_some_and(crate::keys::is_modifier) {
                return String::new();
            }
            let layout = foreground_layout();
            let scancode = u32::from(key.scancode) | if key.extended { 0xE000 } else { 0 };
            let vkey = match key.vkey {
                1..=0xFE => key.vkey,
                // SAFETY: a plain query.
                _ => unsafe { MapVirtualKeyExW(scancode, MAPVK_VSC_TO_VK_EX, Some(layout)) as u16 },
            };
            let (state, types) = key_state(held, self.caps.on(), vkey);
            if !types || vkey == 0 {
                return String::new();
            }
            let mut buffer = [0u16; 16];
            // SAFETY: the key state and buffer are ours; flag 4 leaves the layout's dead-key
            // state alone (Windows 10 1607 and later).
            let n = unsafe {
                ToUnicodeEx(
                    u32::from(vkey),
                    scancode,
                    &state,
                    &mut buffer,
                    4,
                    Some(layout),
                )
            };
            // Negative: a dead key, which types nothing yet.
            match usize::try_from(n) {
                Ok(n) if n > 0 => String::from_utf16_lossy(&buffer[..n.min(buffer.len())]),
                _ => String::new(),
            }
        }

        fn caps_lock(&self) -> bool {
            self.caps.on()
        }
    }
}
