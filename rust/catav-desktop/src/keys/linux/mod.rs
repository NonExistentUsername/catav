//! The keyboard on Linux: the keyboards' evdev devices, read on a thread of their own, and
//! xkbcommon for the text.
//!
//! - **Reading** ([`spawn_reader`]): every `/dev/input/event*` that is a keyboard (udev's
//!   `ID_INPUT_KEYBOARD` test: it has every key from Escape to S, [`is_keyboard`], read from
//!   sysfs before opening, so no other device is ever opened), opened read-only; `poll` over
//!   them, each key's evdev code and value (up, down, repeat) sent to the event loop as a
//!   [`Message`]. Keyboards come and go: inotify on `/dev/input` (made, removed, permissions
//!   changed) has the reader look again at once (without inotify, every [`RESCAN`]); one that
//!   goes away lets go of its keys.
//! - **Access** ([`Message::Access`]): the devices need the `uaccess` udev rule
//!   (`packaging/linux/70-catav-input.rules`), which has logind give the active session's user
//!   an ACL on them. When another session becomes the active one (fast user switching, the
//!   greeter) logind takes it back; an open descriptor would read on regardless, so the reader
//!   asks before each batch whether the device may still be read (`faccessat`), and on the ACL
//!   change (inotify's `IN_ATTRIB`) looks at every open one: a keyboard no longer readable is
//!   closed unread, its keys down let go. [`KeyboardAccess::Denied`]: a keyboard exists but
//!   can't be read; [`KeyboardAccess::NoDevices`]: there is no keyboard. (A user in the `input`
//!   group can read every keyboard in every session: then nothing is taken back.)
//! - **Text** ([`XkbTranslator`]): an xkbcommon state fed every key (evdev code + 8), the
//!   keymap the X server has (xkbcommon-x11: the session's layouts and options, through XWayland
//!   too), or xkbcommon's defaults (`XKB_DEFAULT_*`, else US) when there is no X server. Its
//!   Caps Lock and Num Lock start as the keyboard's lights show them ([`Message::Locks`]). The
//!   active layout (of several) is the server's at start, then follows the keymap's own
//!   switching keys (XKB options); a desktop's own switcher (GNOME's, KDE's) isn't followed:
//!   whether a key types text, all the cat needs, doesn't change with it, only which text.
//! - **ISO**: the first press of `KEY_102ND` (the key left of Z). The devices' key bitmaps can't
//!   tell: a USB keyboard's HID descriptor lists the ISO key on ANSI boards too.
//!
//! The reader keeps only which keys of each keyboard are down (to let go of them should the
//! keyboard go away) and sends the codes only to the event loop; the text is made there, for the
//! one event it belongs to.

use super::{KeyboardAccess, Press};

/// What the reader thread sends the event loop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Message {
    /// A key: its evdev code and value (0 up, 1 down, 2 repeat).
    Key { code: u16, value: i32 },
    /// Whether the keyboards can be read, at start and whenever it changes.
    Access(KeyboardAccess),
    /// A keyboard was opened: its Caps Lock and Num Lock lights.
    Locks { caps: bool, num: bool },
}

/// Whether a device with the keys `has` is a keyboard, as udev's `input_id` decides
/// `ID_INPUT_KEYBOARD`: every key from evdev 1 to 31 (Escape, the number row, Q to ], Return,
/// left Ctrl, A, S).
pub fn is_keyboard(has: impl Fn(u16) -> bool) -> bool {
    (1..32).all(has)
}

/// Whether a device is a keyboard ([`is_keyboard`]) by its key bitmap as sysfs shows it
/// (`/sys/class/input/eventN/device/capabilities/key`, readable by anyone: hexadecimal words of
/// `long_bits` bits, the highest first); `None` if the text isn't one.
pub fn sysfs_keyboard(capabilities: &str, long_bits: u32) -> Option<bool> {
    let words: Vec<u64> = capabilities
        .split_whitespace()
        .map(|w| u64::from_str_radix(w, 16).ok())
        .collect::<Option<_>>()?;
    if words.is_empty() {
        return None;
    }
    let has = |code: u16| {
        let (word, bit) = (u32::from(code) / long_bits, u32::from(code) % long_bits);
        words
            .len()
            .checked_sub(1 + word as usize)
            .is_some_and(|i| words[i] >> bit & 1 == 1)
    };
    Some(is_keyboard(has))
}

/// The access state from the keyboards open and the keyboards that couldn't be read.
pub fn access(keyboards: usize, denied: usize) -> KeyboardAccess {
    if keyboards > 0 {
        KeyboardAccess::Ok
    } else if denied > 0 {
        KeyboardAccess::Denied
    } else {
        KeyboardAccess::NoDevices
    }
}

/// An evdev key value as a press.
pub fn press(value: i32) -> Option<Press> {
    match value {
        0 => Some(Press::Up),
        1 => Some(Press::Down),
        2 => Some(Press::Repeat),
        _ => None,
    }
}

#[cfg(target_os = "linux")]
mod keymap;
#[cfg(target_os = "linux")]
mod reader;

#[cfg(target_os = "linux")]
pub use keymap::*;
#[cfg(target_os = "linux")]
pub use reader::*;
