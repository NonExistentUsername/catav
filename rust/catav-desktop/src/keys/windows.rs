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
//! **The rule for the synthetic Ctrl:** a left Ctrl down (set-1 0x1D, no E0, no E1) is held back
//! until the next record; if that is the right Alt going down (E0 38) within [`RawKeys::TICK`]
//! (the two are made together, so in practice in the same tick of `GetMessageTime`), the Ctrl is
//! dropped, and so is the next left Ctrl up while the right Alt is down or within a tick of its
//! release (AltGr's release; later, a left Ctrl up is a real one). The other order (the right
//! Alt, then a left Ctrl down in the same tick) is dropped too. A held-back Ctrl with nothing
//! after it goes through after [`RawKeys::GRACE`]. A Ctrl with the simulated-key bit (0x200 on
//! its scan code, as low-level hooks see it) is dropped as well. Whether Raw Input reports the
//! synthetic Ctrl at all (low-level hooks and `WM_KEYDOWN` do) is for a real Windows run to show:
//! if it doesn't, the rule never fires, and AltGr comes as the right Alt alone all the same.
//!
//! **Caps Lock:** `GetKeyState(VK_CAPITAL) & 1` is the thread's own key state, which follows
//! the keyboard messages the thread reads; the cat's window never has the focus, so it may not
//! follow. [`CapsTracker`] takes the reading at each Caps Lock press: when it changes, it is the
//! state; when it stands still, the tracker toggles its own, from the reading at start.
//!
//! The pure parts (the records, [`RawKeys`], [`key_state`], [`CapsTracker`]) build and are
//! tested on every OS; the Win32 calls only on Windows.

use super::Press;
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
#[derive(Clone, Debug, Default)]
pub struct RawKeys {
    /// A left Ctrl down held back, and when it was taken.
    pending: Option<(RawKeyboard, f64)>,
    /// A synthetic left Ctrl went down: the next left Ctrl up is its, while the right Alt is
    /// down (`Some(None)`) or within a tick of its release (`Some(Some(time))`).
    synthetic: Option<Option<u32>>,
    /// The last record was the right Alt going down, at this message time.
    right_alt: Option<u32>,
    /// The last record was an E1 prefix: the next is the rest of Pause (or Break).
    e1: bool,
}

impl RawKeys {
    /// How far apart (message time, ms) Windows' synthetic left Ctrl and the right Alt may be:
    /// the same tick of the system clock, or the next one.
    pub const TICK: u32 = 20;
    /// How long a held-back left Ctrl with nothing after it waits (seconds).
    pub const GRACE: f64 = 0.02;

    pub fn new() -> RawKeys {
        RawKeys::default()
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
                out.push(ctrl.key());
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
            if right_alt.is_some_and(|t| raw.time.wrapping_sub(t) <= Self::TICK) {
                self.synthetic = Some(None);
            } else {
                self.pending = Some((raw, now));
            }
            return out;
        }
        if raw.left_ctrl() && raw.up() {
            let synthetic = self.synthetic.take();
            if synthetic.is_some_and(|up| up.is_none_or(|t| raw.time.wrapping_sub(t) <= Self::TICK))
            {
                return out;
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
        match self.pending {
            Some((ctrl, at)) if now >= at + Self::GRACE => {
                self.pending = None;
                vec![ctrl.key()]
            }
            _ => vec![],
        }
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
    use super::{CapsTracker, RawKeyboard, WinKey, key_state};
    use crate::keys::table::{self, ISO_SCANCODE};
    use crate::keys::{Press, Translator};
    use catav_core::keyboard::key_code::KeyCode;
    use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
    use std::cell::RefCell;
    use windows::Win32::Foundation::{HWND, LPARAM};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyState, GetKeyboardLayout, MAPVK_VSC_TO_VK_EX, MapVirtualKeyExW, ToUnicodeEx,
        VK_CAPITAL,
    };
    use windows::Win32::UI::Input::{
        GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE, RAWINPUTHEADER, RID_INPUT,
        RIDEV_INPUTSINK, RIM_TYPEKEYBOARD, RegisterRawInputDevices,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetMessageTime, GetWindowThreadProcessId,
    };

    /// The records between the window procedure and the event loop's turn: at most this many
    /// (the loop takes them every turn; a stalled loop drops the newest, never blocks).
    const QUEUE_MAX: usize = 256;

    thread_local! {
        static QUEUE: RefCell<Vec<RawKeyboard>> = const { RefCell::new(Vec::new()) };
    }

    /// Asks for the keyboard's Raw Input at `hwnd`, the cat's window, in the background too.
    pub fn register(hwnd: HWND) -> Result<(), String> {
        let device = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        // SAFETY: one device, sized as the API wants; `hwnd` is our own live window.
        unsafe { RegisterRawInputDevices(&[device], std::mem::size_of::<RAWINPUTDEVICE>() as u32) }
            .map_err(|e| format!("RegisterRawInputDevices: {e}"))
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
        let record = RawKeyboard {
            make_code: k.MakeCode,
            flags: k.Flags,
            vkey: k.VKey,
            time,
        };
        QUEUE.with(|q| {
            if let Ok(mut q) = q.try_borrow_mut()
                && q.len() < QUEUE_MAX
            {
                q.push(record);
            }
        });
    }

    /// The records queued since the last call, oldest first.
    pub fn take_input() -> Vec<RawKeyboard> {
        QUEUE.with(|q| {
            q.try_borrow_mut()
                .map(|mut q| std::mem::take(&mut *q))
                .unwrap_or_default()
        })
    }

    fn caps_read() -> bool {
        // SAFETY: reads a key's state; no pointers.
        unsafe { GetKeyState(i32::from(VK_CAPITAL.0)) & 1 != 0 }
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

        fn translate(&mut self, key: WinKey, press: Press, held: &[KeyCode]) -> String {
            let code = table::from_scancode(key.scancode, key.extended, PhysicalLayout::PcAnsi);
            if code == Some(KeyCode::CAPS_LOCK) && press == Press::Down {
                self.caps.pressed(caps_read());
            }
            if press == Press::Up || code.is_some_and(crate::keys::is_modifier) {
                return String::new();
            }
            // SAFETY: plain queries; the foreground window may be none (layout 0 = ours).
            let layout = unsafe {
                let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
                GetKeyboardLayout(thread)
            };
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
