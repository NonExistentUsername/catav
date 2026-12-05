//! The hide shortcut on Windows: `RegisterHotKey` on a message-only window of its own, on the
//! loop's thread (winit's loop dispatches its messages), with the virtual key the shortcut's
//! physical key is in the layout the person types with (the key's scan code, through
//! `MapVirtualKeyExW`). `WM_HOTKEY` calls the callback the app gave (it sends
//! `UserEvent::Hotkey`); the app registers again when the shortcut or the layout changes
//! (`keys::LabelSource::changed`), and unregisters while a new shortcut is recorded.
//!
//! Raw Input still sees the chord's keys (they go through the password gate as any), and Windows
//! doesn't deliver a hotkey to the lock screen's desktop. Linux has no registration: the key flow
//! matches the chord itself (`flow::KeyFlow`).
//!
//! The pure part, the chord's `RegisterHotKey` flags, builds and tests everywhere.
//!
//! Privacy: nothing here reads a key; the OS says only that the registered chord was pressed.

use catav_core::input::key_event::ModifierSet;
use catav_core::keyboard::key_code::KeyCode;
use catav_shell::shortcut::{Note, Recorded, Shortcut, record};

/// `RegisterHotKey`'s modifier flags (`MOD_*`).
pub const MOD_ALT: u32 = 0x1;
pub const MOD_CONTROL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;
pub const MOD_WIN: u32 = 0x8;
/// A held chord doesn't repeat (R9: it toggles once).
pub const MOD_NOREPEAT: u32 = 0x4000;

/// The `RegisterHotKey` flags for a chord's modifiers, no repeat.
pub fn mod_flags(modifiers: ModifierSet) -> u32 {
    let mut flags = MOD_NOREPEAT;
    for (modifier, flag) in [
        (ModifierSet::OPTION, MOD_ALT),
        (ModifierSet::CONTROL, MOD_CONTROL),
        (ModifierSet::SHIFT, MOD_SHIFT),
        (ModifierSet::COMMAND, MOD_WIN),
    ] {
        if modifiers.contains(modifier) {
            flags |= flag;
        }
    }
    flags
}

/// What registering the shortcut came to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Registered {
    /// No shortcut is set (or it was let go).
    Off,
    /// The OS will tell the app when it is pressed.
    Active,
    /// The OS refused: another app owns the chord (or the layout has no such key).
    Failed,
}

/// What the recorder and the registration have to say, for Settings: whether the next chord is
/// the new shortcut, a chord that wasn't one, and whether another app has the registered one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Shortcuts {
    recording: bool,
    invalid: bool,
    taken: bool,
}

impl Shortcuts {
    pub fn recording(&self) -> bool {
        self.recording
    }

    /// Recording starts or stops; the last chord's note goes.
    pub fn set_recording(&mut self, on: bool) {
        self.recording = on;
        self.invalid = false;
    }

    /// Whether recording must end now: Settings has closed (any way: its button, the window
    /// manager, `Action::Close`, the probe) or lost the focus (the next chord would be typed into
    /// another app and taken as the shortcut without a word).
    pub fn must_stop(&self, settings_open: bool, focus_lost: bool) -> bool {
        self.recording && (!settings_open || focus_lost)
    }

    /// The shortcut to have registered or matched: `saved`, and none while recording.
    pub fn active(&self, saved: Option<Shortcut>) -> Option<Shortcut> {
        saved.filter(|_| !self.recording)
    }

    /// What registering the saved shortcut came to; only a refusal is remembered.
    pub fn registered(&mut self, registered: Registered) {
        self.taken = registered == Registered::Failed;
    }

    /// A chord from the keys the cat read, while recording: the new shortcut if it is one
    /// (recording ends), a note if it isn't, nothing for Esc (recording ends).
    pub fn chord(&mut self, held: ModifierSet, code: KeyCode) -> Option<Shortcut> {
        if !self.recording {
            return None;
        }
        match record(held, code) {
            Recorded::Taken(shortcut) => {
                self.set_recording(false);
                Some(shortcut)
            }
            Recorded::Invalid => {
                self.invalid = true;
                None
            }
            Recorded::Cancelled => {
                self.set_recording(false);
                None
            }
        }
    }

    /// The word beside the recorder: a chord that isn't one first, else a shortcut another app
    /// has (not while recording, which registers none).
    pub fn note(&self) -> Option<Note> {
        if self.invalid {
            Some(Note::Invalid)
        } else if self.taken && !self.recording {
            Some(Note::Taken)
        } else {
            None
        }
    }
}

#[cfg(windows)]
pub use os::Hotkey;

#[cfg(windows)]
mod os {
    use super::{Registered, mod_flags};
    use crate::keys::table;
    use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
    use catav_shell::shortcut::Shortcut;
    use std::cell::RefCell;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        MAPVK_VSC_TO_VK_EX, MapVirtualKeyExW, RegisterHotKey, UnregisterHotKey,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, HWND_MESSAGE, RegisterClassExW,
        WINDOW_EX_STYLE, WM_HOTKEY, WNDCLASSEXW, WS_OVERLAPPED,
    };
    use windows::core::w;

    /// The one hotkey's id at the window.
    const ID: i32 = 1;

    /// A window's handle and what its `WM_HOTKEY` calls.
    type Notify = (isize, Box<dyn Fn()>);

    thread_local! {
        /// What `WM_HOTKEY` calls at each window (by handle): this thread's window procedure
        /// runs on the thread that made the windows.
        static NOTIFY: RefCell<Vec<Notify>> = const { RefCell::new(Vec::new()) };
    }

    extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if msg == WM_HOTKEY && wparam.0 == ID as usize {
            NOTIFY.with(|n| {
                if let Ok(n) = n.try_borrow()
                    && let Some((_, notify)) = n.iter().find(|(h, _)| *h == hwnd.0 as isize)
                {
                    notify();
                }
            });
            return LRESULT(0);
        }
        // SAFETY: the default handling of a message this window got.
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    }

    /// The hide shortcut registered with Windows, at a message-only window.
    pub struct Hotkey {
        hwnd: HWND,
        registered: bool,
    }

    impl Hotkey {
        /// The window, on this thread (the loop's); `notify` runs in the loop when the registered
        /// chord is pressed.
        pub fn new(notify: impl Fn() + 'static) -> Result<Hotkey, String> {
            let err = |what: &str, e: windows::core::Error| format!("{what}: {e}");
            // SAFETY: the class and window are ours; the handle is checked, and destroyed in
            // `Drop`.
            let hwnd = unsafe {
                let module = GetModuleHandleW(None).map_err(|e| err("GetModuleHandleW", e))?;
                let class = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    lpfnWndProc: Some(wndproc),
                    hInstance: module.into(),
                    lpszClassName: w!("CatavHotkey"),
                    ..Default::default()
                };
                // Registered already by an earlier one: that's fine.
                RegisterClassExW(&class);
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("CatavHotkey"),
                    w!("Catav hotkey"),
                    WS_OVERLAPPED,
                    0,
                    0,
                    0,
                    0,
                    Some(HWND_MESSAGE),
                    None,
                    Some(module.into()),
                    None,
                )
                .map_err(|e| err("CreateWindowExW", e))?
            };
            NOTIFY.with(|n| n.borrow_mut().push((hwnd.0 as isize, Box::new(notify))));
            Ok(Hotkey {
                hwnd,
                registered: false,
            })
        }

        /// The window, for a test to send it a message.
        pub fn hwnd(&self) -> HWND {
            self.hwnd
        }

        /// Registers `shortcut` (the old one let go first; `None` leaves none) for the physical
        /// key's virtual key in the foreground keyboard layout, `shape`: the cat's keyboard
        /// (ANSI or ISO).
        pub fn set(&mut self, shortcut: Option<Shortcut>, shape: PhysicalLayout) -> Registered {
            if std::mem::take(&mut self.registered) {
                // SAFETY: our window and the id it registered.
                let _ = unsafe { UnregisterHotKey(Some(self.hwnd), ID) };
            }
            let Some(shortcut) = shortcut else {
                return Registered::Off;
            };
            let Some((scancode, extended)) = table::to_scancode(shortcut.code, shape) else {
                return Registered::Failed;
            };
            let scancode = u32::from(scancode) | if extended { 0xE000 } else { 0 };
            let layout = crate::keys::windows::foreground_layout();
            // SAFETY: a plain query.
            let vkey = unsafe { MapVirtualKeyExW(scancode, MAPVK_VSC_TO_VK_EX, Some(layout)) };
            if vkey == 0 {
                return Registered::Failed;
            }
            let modifiers = windows::Win32::UI::Input::KeyboardAndMouse::HOT_KEY_MODIFIERS(
                mod_flags(shortcut.modifiers),
            );
            // SAFETY: our own live window; undone in `set` and `Drop`.
            match unsafe { RegisterHotKey(Some(self.hwnd), ID, modifiers, vkey) } {
                Ok(()) => {
                    self.registered = true;
                    Registered::Active
                }
                Err(_) => Registered::Failed,
            }
        }
    }

    impl Drop for Hotkey {
        fn drop(&mut self) {
            self.set(None, PhysicalLayout::PcAnsi);
            let own = self.hwnd.0 as isize;
            NOTIFY.with(|n| n.borrow_mut().retain(|(h, _)| *h != own));
            // SAFETY: our own window.
            let _ = unsafe { DestroyWindow(self.hwnd) };
        }
    }
}
