//! The Win32 calls: Raw Input registration and its queue, the session notifications, the layout and
//! `ToUnicodeEx`, and the translator and label source on them.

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
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, HKL, MAPVK_VSC_TO_VK_EX, MapVirtualKeyExW,
    ToUnicodeEx, VK_CAPITAL,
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
        let n = unsafe { ToUnicodeEx(u32::from(vkey), 0, &state, &mut buffer, 4, Some(layout)) };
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
