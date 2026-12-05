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
pub use os::*;

#[cfg(target_os = "linux")]
mod os {
    use super::{Message, access, is_keyboard, sysfs_keyboard};
    use crate::keys::table::{self, evdev_codes};
    use crate::keys::{KeyboardAccess, LabelSource, Press, Translator};
    use catav_core::keyboard::key_code::KeyCode;
    use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
    use evdev::{Device, EventType, LedCode};
    use std::ffi::CString;
    use std::fs::OpenOptions;
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    use std::path::{Path, PathBuf};
    use std::thread::JoinHandle;
    use std::time::{Duration, Instant};
    use x11rb::connection::Connection as _;
    use x11rb::protocol::Event;
    use x11rb::protocol::xkb::{
        ConnectionExt as _, EventType as XkbEventType, MapPart, SelectEventsAux,
    };
    use x11rb::xcb_ffi::XCBConnection;
    use xkbcommon::xkb;

    /// Where the input devices are.
    pub const INPUT_DIR: &str = "/dev/input";
    /// Where sysfs describes them.
    const SYS_INPUT: &str = "/sys/class/input";
    /// How often the devices are looked for again without inotify (keyboards plugged in,
    /// access granted).
    pub const RESCAN: Duration = Duration::from_secs(3);
    /// With inotify, a look now and then anyway.
    const SAFETY_RESCAN: Duration = Duration::from_secs(30);
    /// Key codes past this are buttons (a keyboard's touchpad) and media keys: not read.
    const KEYS_END: u16 = 0x100;

    /// Starts the reader thread over the devices in `dir` ([`INPUT_DIR`]); it hands each
    /// message to `send` and stops when `send` says the loop is gone (false).
    pub fn spawn_reader(
        dir: PathBuf,
        send: impl FnMut(Message) -> bool + Send + 'static,
    ) -> io::Result<JoinHandle<()>> {
        spawn_reader_with(dir, readable_now, send)
    }

    /// [`spawn_reader`], with `readable` saying whether a device may be read now (tests stand
    /// in for the OS's access check).
    pub fn spawn_reader_with(
        dir: PathBuf,
        readable: impl Fn(&Path) -> bool + Send + 'static,
        send: impl FnMut(Message) -> bool + Send + 'static,
    ) -> io::Result<JoinHandle<()>> {
        std::thread::Builder::new()
            .name("catav-keys".to_string())
            .spawn(move || Reader::new(dir, readable).run(send))
    }

    /// Whether this process may read `path` now: logind's ACL for the active session, which
    /// it takes back when another session becomes the active one. An open descriptor would go
    /// on reading regardless, so the reader asks before each batch.
    fn readable_now(path: &Path) -> bool {
        let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
            return false;
        };
        // SAFETY: a NUL-terminated path; no other pointers.
        unsafe { libc::faccessat(libc::AT_FDCWD, path.as_ptr(), libc::R_OK, libc::AT_EACCESS) == 0 }
    }

    /// An inotify descriptor on `dir`: devices made, removed, or their permissions (ACLs)
    /// changed. `None` without inotify or the directory.
    fn watch(dir: &Path) -> Option<OwnedFd> {
        // SAFETY: plain calls; the descriptor is owned from here on.
        let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
        if fd < 0 {
            return None;
        }
        // SAFETY: `fd` is a fresh descriptor of ours.
        let fd = unsafe { OwnedFd::from_raw_fd(fd) };
        let path = CString::new(dir.as_os_str().as_bytes()).ok()?;
        let mask = libc::IN_ATTRIB | libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_TO;
        // SAFETY: our descriptor and a NUL-terminated path.
        let wd = unsafe { libc::inotify_add_watch(fd.as_raw_fd(), path.as_ptr(), mask) };
        (wd >= 0).then_some(fd)
    }

    /// Reads inotify's events away (the reader looks at the devices again, whatever they say).
    fn drain(fd: &OwnedFd) {
        let mut buffer = [0u8; 4096];
        loop {
            // SAFETY: reads into our buffer, at most its length.
            let n = unsafe { libc::read(fd.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len()) };
            if n <= 0 {
                return;
            }
        }
    }

    /// Whether the device `name` (`event7`) is a keyboard by sysfs; `None` if sysfs can't say.
    fn sysfs_says(name: &str) -> Option<bool> {
        let path = Path::new(SYS_INPUT)
            .join(name)
            .join("device/capabilities/key");
        let text = std::fs::read_to_string(path).ok()?;
        sysfs_keyboard(&text, usize::BITS)
    }

    /// An open keyboard and its keys down.
    struct Open {
        path: PathBuf,
        inode: u64,
        device: Device,
        down: Vec<u16>,
    }

    struct Reader<R> {
        dir: PathBuf,
        readable: R,
        open: Vec<Open>,
        /// Keyboards that can't be read.
        denied: usize,
        access: Option<KeyboardAccess>,
    }

    impl<R: Fn(&Path) -> bool> Reader<R> {
        fn new(dir: PathBuf, readable: R) -> Reader<R> {
            Reader {
                dir,
                readable,
                open: vec![],
                denied: 0,
                access: None,
            }
        }

        fn run(mut self, mut send: impl FnMut(Message) -> bool) {
            let notify = watch(&self.dir);
            let every = if notify.is_some() {
                SAFETY_RESCAN
            } else {
                RESCAN
            };
            let mut next_scan = Instant::now();
            loop {
                if Instant::now() >= next_scan {
                    if !self.scan(&mut send) {
                        return;
                    }
                    next_scan = Instant::now() + every;
                }
                let wait = next_scan.saturating_duration_since(Instant::now());
                let mut fds: Vec<libc::pollfd> = notify
                    .iter()
                    .map(|fd| fd.as_raw_fd())
                    .chain(self.open.iter().map(|o| o.device.as_raw_fd()))
                    .map(|fd| libc::pollfd {
                        fd,
                        events: libc::POLLIN,
                        revents: 0,
                    })
                    .collect();
                let ms = i32::try_from(wait.as_millis() + 1).unwrap_or(i32::MAX);
                // SAFETY: `fds` is a live array of `fds.len()` pollfds.
                let n = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, ms) };
                if n < 0 {
                    if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                        // Not a signal: wait for the next scan rather than spin.
                        std::thread::sleep(wait.max(Duration::from_millis(100)));
                    }
                    continue;
                }
                if n == 0 {
                    continue;
                }
                let devices = match &notify {
                    Some(fd) => {
                        if fds[0].revents != 0 {
                            drain(fd);
                            // A device came, went, or its access changed: look again now.
                            next_scan = Instant::now();
                        }
                        &fds[1..]
                    }
                    None => &fds[..],
                };
                let mut lost = vec![];
                for (i, fd) in devices.iter().enumerate() {
                    if fd.revents == 0 {
                        continue;
                    }
                    if fd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                        lost.push(i);
                        continue;
                    }
                    // No longer this session's: the batch is dropped unread, and the device.
                    if !(self.readable)(&self.open[i].path) {
                        lost.push(i);
                        continue;
                    }
                    match self.read(i, &mut send) {
                        Ok(true) => {}
                        Ok(false) => return,
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                        Err(_) => lost.push(i),
                    }
                }
                if !lost.is_empty() {
                    if !self.close(lost, &mut send) {
                        return;
                    }
                    // Gone, or no longer readable: the scan says which, and reports.
                    next_scan = Instant::now();
                }
            }
        }

        /// Closes the devices at `indices` (ascending), letting go of their keys down. False
        /// when the loop is gone.
        fn close(&mut self, indices: Vec<usize>, send: &mut impl FnMut(Message) -> bool) -> bool {
            for i in indices.into_iter().rev() {
                let gone = self.open.remove(i);
                for code in gone.down {
                    if !send(Message::Key { code, value: 0 }) {
                        return false;
                    }
                }
            }
            true
        }

        /// The keys device `i` has ready. False when the loop is gone.
        fn read(&mut self, i: usize, send: &mut impl FnMut(Message) -> bool) -> io::Result<bool> {
            let open = &mut self.open[i];
            for event in open.device.fetch_events()? {
                if event.event_type() != EventType::KEY || event.code() >= KEYS_END {
                    continue;
                }
                let (code, value) = (event.code(), event.value());
                match value {
                    0 => open.down.retain(|c| *c != code),
                    1 if !open.down.contains(&code) => open.down.push(code),
                    _ => {}
                }
                if !send(Message::Key { code, value }) {
                    return Ok(false);
                }
            }
            Ok(true)
        }

        /// Closes the keyboards no longer readable (or gone) and opens the readable ones not
        /// open yet; devices sysfs says aren't keyboards are never opened. False when the loop
        /// is gone.
        fn scan(&mut self, send: &mut impl FnMut(Message) -> bool) -> bool {
            let mut present = vec![];
            let mut denied = 0;
            let entries = std::fs::read_dir(&self.dir).into_iter().flatten().flatten();
            for entry in entries {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !name.starts_with("event") {
                    continue;
                }
                let path = entry.path();
                let Ok(meta) = std::fs::metadata(&path) else {
                    continue;
                };
                let inode = meta.ino();
                present.push(inode);
                if self.open.iter().any(|o| o.inode == inode) {
                    continue;
                }
                let keyboard = sysfs_says(&name);
                if keyboard == Some(false) {
                    continue;
                }
                if !(self.readable)(&path) {
                    denied += 1;
                    continue;
                }
                match open_keyboard(&path) {
                    Ok(Some(device)) => {
                        let lights = device.get_led_state().ok();
                        self.open.push(Open {
                            path,
                            inode,
                            device,
                            down: vec![],
                        });
                        if let Some(lights) = lights {
                            let locks = Message::Locks {
                                caps: lights.contains(LedCode::LED_CAPSL),
                                num: lights.contains(LedCode::LED_NUML),
                            };
                            if !send(locks) {
                                return false;
                            }
                        }
                    }
                    Ok(None) => {}
                    Err(e) if e.kind() == io::ErrorKind::PermissionDenied => denied += 1,
                    Err(_) => {}
                }
            }
            let stale: Vec<usize> = (0..self.open.len())
                .filter(|&i| {
                    let o = &self.open[i];
                    !present.contains(&o.inode) || !(self.readable)(&o.path)
                })
                .collect();
            denied += stale
                .iter()
                .filter(|&&i| present.contains(&self.open[i].inode))
                .count();
            self.denied = denied;
            self.close(stale, send) && self.report(send)
        }

        /// Sends the access state if it changed. False when the loop is gone.
        fn report(&mut self, send: &mut impl FnMut(Message) -> bool) -> bool {
            let now = access(self.open.len(), self.denied);
            if self.access == Some(now) {
                return true;
            }
            self.access = Some(now);
            send(Message::Access(now))
        }
    }

    /// The device at `path` if it is a keyboard (read-only, non-blocking); `None` if it isn't.
    fn open_keyboard(path: &Path) -> io::Result<Option<Device>> {
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(path)?;
        let device = Device::from_fd(file.into())?;
        let keyboard = device
            .supported_keys()
            .is_some_and(|keys| is_keyboard(|c| keys.contains(evdev::KeyCode::new(c))));
        Ok(keyboard.then_some(device))
    }

    /// Linux's keys: evdev codes through the table, xkbcommon for the text.
    pub struct XkbTranslator {
        /// The state and its keymap; none if xkbcommon has no keymap at all (its data missing):
        /// then keys type nothing and Caps Lock is kept by its key and the lights.
        xkb: Option<(xkb::State, xkb::Keymap)>,
        caps: bool,
        source: &'static str,
    }

    impl XkbTranslator {
        /// With the X server's keymap, or xkbcommon's defaults without one.
        pub fn new() -> XkbTranslator {
            XkbTranslator::from_x_server()
                .or_else(|| XkbTranslator::from_names("", ""))
                .unwrap_or(XkbTranslator {
                    xkb: None,
                    caps: false,
                    source: "no keymap",
                })
        }

        /// With the layout and variant named (RMLVO, the default rules and model): `None` if
        /// xkbcommon can't make the keymap (no xkb-data).
        pub fn from_names(layout: &str, variant: &str) -> Option<XkbTranslator> {
            let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
            let keymap = xkb::Keymap::new_from_names(
                &context,
                "",
                "",
                layout,
                variant,
                None,
                xkb::KEYMAP_COMPILE_NO_FLAGS,
            )?;
            Some(XkbTranslator {
                xkb: Some((xkb::State::new(&keymap), keymap)),
                caps: false,
                source: "xkbcommon's defaults",
            })
        }

        /// With the keymap and state of the X server's core keyboard (its connection closed
        /// after).
        fn from_x_server() -> Option<XkbTranslator> {
            let (conn, _) = x11rb::xcb_ffi::XCBConnection::connect(None).ok()?;
            let (mut major, mut minor, mut event, mut error) = (0, 0, 0, 0);
            let ok = xkb::x11::setup_xkb_extension(
                &conn,
                xkb::x11::MIN_MAJOR_XKB_VERSION,
                xkb::x11::MIN_MINOR_XKB_VERSION,
                xkb::x11::SetupXkbExtensionFlags::NoFlags,
                &mut major,
                &mut minor,
                &mut event,
                &mut error,
            );
            if !ok {
                return None;
            }
            let device = xkb::x11::get_core_keyboard_device_id(&conn);
            if device < 0 {
                return None;
            }
            let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
            let keymap = xkb::x11::keymap_new_from_device(
                &context,
                &conn,
                device,
                xkb::KEYMAP_COMPILE_NO_FLAGS,
            );
            if keymap.get_raw_ptr().is_null() {
                return None;
            }
            let state = xkb::x11::state_new_from_device(&keymap, &conn, device);
            if state.get_raw_ptr().is_null() {
                return None;
            }
            Some(XkbTranslator {
                xkb: Some((state, keymap)),
                caps: false,
                source: "the X server",
            })
        }

        /// Where the keymap came from, for the probe's log.
        pub fn source(&self) -> &'static str {
            self.source
        }

        /// Caps Lock and Num Lock as a keyboard's lights show them.
        pub fn set_locks(&mut self, caps: bool, num: bool) {
            self.caps = caps;
            let Some((state, keymap)) = &mut self.xkb else {
                return;
            };
            let mut locked = state.serialize_mods(xkb::STATE_MODS_LOCKED);
            for (name, on) in [(xkb::MOD_NAME_CAPS, caps), (xkb::MOD_NAME_NUM, num)] {
                let index = keymap.mod_get_index(name);
                if index >= 32 {
                    continue;
                }
                if on {
                    locked |= 1 << index;
                } else {
                    locked &= !(1 << index);
                }
            }
            let (depressed, latched) = (
                state.serialize_mods(xkb::STATE_MODS_DEPRESSED),
                state.serialize_mods(xkb::STATE_MODS_LATCHED),
            );
            let layouts = (
                state.serialize_layout(xkb::STATE_LAYOUT_DEPRESSED),
                state.serialize_layout(xkb::STATE_LAYOUT_LATCHED),
                state.serialize_layout(xkb::STATE_LAYOUT_LOCKED),
            );
            state.update_mask(depressed, latched, locked, layouts.0, layouts.1, layouts.2);
        }
    }

    impl Default for XkbTranslator {
        fn default() -> XkbTranslator {
            XkbTranslator::new()
        }
    }

    impl Translator for XkbTranslator {
        type Key = u16;

        fn code(&self, key: u16, layout: PhysicalLayout) -> Option<KeyCode> {
            table::from_evdev(key, layout)
        }

        fn is_iso_key(&self, key: u16) -> bool {
            key == evdev_codes::KEY_102ND
        }

        fn translate(&mut self, key: u16, press: Press, _held: &[KeyCode], text: bool) -> String {
            let Some((state, _)) = &mut self.xkb else {
                if key == evdev_codes::KEY_CAPSLOCK && press == Press::Down {
                    self.caps = !self.caps;
                }
                return String::new();
            };
            let keycode = xkb::Keycode::new(u32::from(key) + 8);
            // The text before the key changes the state (xkbcommon's convention). Alt+key is a
            // shortcut, not text (AltGr is a level of its own, not Alt). Without `text` (the
            // password gate shut) the state is fed and no text is made.
            let text = match press {
                Press::Up => String::new(),
                _ if !text => String::new(),
                _ if state.mod_name_is_active(xkb::MOD_NAME_ALT, xkb::STATE_MODS_EFFECTIVE) => {
                    String::new()
                }
                _ => state.key_get_utf8(keycode),
            };
            match press {
                Press::Down => {
                    state.update_key(keycode, xkb::KeyDirection::Down);
                }
                Press::Up => {
                    state.update_key(keycode, xkb::KeyDirection::Up);
                }
                Press::Repeat => {}
            }
            text
        }

        fn caps_lock(&self) -> bool {
            match &self.xkb {
                Some((state, _)) => {
                    state.mod_name_is_active(xkb::MOD_NAME_CAPS, xkb::STATE_MODS_LOCKED)
                }
                None => self.caps,
            }
        }
    }

    /// The keycap labels in the layout active now: what each key types at its first level, in
    /// the X server's current group (GNOME's and KDE's layout switchers set it; under XWayland
    /// the server's keymap is XWayland's). A state of its own, never the reader's, with no
    /// modifier and no lock but the group: it uses no key the person pressed.
    ///
    /// The server tells (XKB events, on a connection kept open and read on the slow tick, no
    /// thread) when the group, the keyboard or its map changes.
    pub struct XkbLabels {
        x: Option<XConnection>,
        keymap: Option<xkb::Keymap>,
        /// At level 0 of the active group.
        state: Option<xkb::State>,
        /// The server's effective group, as the last event or keymap said.
        group: u8,
        /// The keymap or group changed since the labels' state was made.
        stale: bool,
    }

    /// The X connection the XKB events come on.
    struct XConnection {
        conn: XCBConnection,
        device: i32,
    }

    impl XkbLabels {
        /// Follows the X server's keyboard, or xkbcommon's defaults (US) when there is no X
        /// server; those never change.
        pub fn new() -> XkbLabels {
            let x = XkbLabels::connect();
            let mut labels = XkbLabels {
                x,
                keymap: None,
                state: None,
                group: 0,
                stale: true,
            };
            labels.rebuild();
            labels
        }

        fn connect() -> Option<XConnection> {
            let (conn, _) = XCBConnection::connect(None).ok()?;
            let (mut major, mut minor, mut event, mut error) = (0, 0, 0, 0);
            let ok = xkb::x11::setup_xkb_extension(
                &conn,
                xkb::x11::MIN_MAJOR_XKB_VERSION,
                xkb::x11::MIN_MINOR_XKB_VERSION,
                xkb::x11::SetupXkbExtensionFlags::NoFlags,
                &mut major,
                &mut minor,
                &mut event,
                &mut error,
            );
            let device = xkb::x11::get_core_keyboard_device_id(&conn);
            if !ok || device < 0 {
                return None;
            }
            // The state's, the keyboard's and the map's changes, all of them (the server's
            // detail filter for the group alone isn't one Docker can try): `changed` below
            // reads only the group of a state event, and only on the slow tick.
            let maps = MapPart::KEY_TYPES
                | MapPart::KEY_SYMS
                | MapPart::MODIFIER_MAP
                | MapPart::EXPLICIT_COMPONENTS
                | MapPart::KEY_ACTIONS
                | MapPart::KEY_BEHAVIORS
                | MapPart::VIRTUAL_MODS
                | MapPart::VIRTUAL_MOD_MAP;
            conn.xkb_select_events(
                x11rb::protocol::xkb::ID::USE_CORE_KBD.into(),
                XkbEventType::from(0u16),
                XkbEventType::NEW_KEYBOARD_NOTIFY
                    | XkbEventType::MAP_NOTIFY
                    | XkbEventType::STATE_NOTIFY,
                maps,
                maps,
                &SelectEventsAux::default(),
            )
            .ok()?;
            conn.flush().ok()?;
            Some(XConnection { conn, device })
        }

        /// The keymap and group as the server has them now (or xkbcommon's defaults).
        fn rebuild(&mut self) {
            self.stale = false;
            let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
            let mut group = 0;
            let keymap = match &self.x {
                Some(x) => {
                    let keymap = xkb::x11::keymap_new_from_device(
                        &context,
                        &x.conn,
                        x.device,
                        xkb::KEYMAP_COMPILE_NO_FLAGS,
                    );
                    if keymap.get_raw_ptr().is_null() {
                        None
                    } else {
                        let live = xkb::x11::state_new_from_device(&keymap, &x.conn, x.device);
                        if !live.get_raw_ptr().is_null() {
                            group = live.serialize_layout(xkb::STATE_LAYOUT_EFFECTIVE);
                        }
                        Some(keymap)
                    }
                }
                None => None,
            }
            .or_else(|| {
                xkb::Keymap::new_from_names(
                    &context,
                    "",
                    "",
                    "",
                    "",
                    None,
                    xkb::KEYMAP_COMPILE_NO_FLAGS,
                )
            });
            self.state = keymap.as_ref().map(|keymap| {
                let mut state = xkb::State::new(keymap);
                // No modifier and no lock (not Caps Lock, not Num Lock): only the group.
                state.update_mask(0, 0, 0, 0, 0, group);
                state
            });
            self.group = u8::try_from(group).unwrap_or(0);
            self.keymap = keymap;
        }
    }

    impl Default for XkbLabels {
        fn default() -> XkbLabels {
            XkbLabels::new()
        }
    }

    impl LabelSource for XkbLabels {
        fn label(&mut self, code: KeyCode, layout: PhysicalLayout) -> Option<String> {
            if self.stale {
                self.rebuild();
            }
            let key = table::to_evdev(code, layout)?;
            let text = self
                .state
                .as_ref()?
                .key_get_utf8(xkb::Keycode::new(u32::from(key) + 8));
            // Nothing (a dead key, a key with no symbol) is no label.
            (!text.is_empty()).then_some(text)
        }

        fn changed(&mut self) -> bool {
            let Some(x) = &self.x else {
                return false;
            };
            let mut changed = false;
            // Every event waiting; the connection is read here, on the slow tick, and nowhere
            // else.
            while let Ok(Some(event)) = x.conn.poll_for_event() {
                match event {
                    Event::XkbStateNotify(e) => {
                        // Only the group is read (its keys, mods and keycode are not).
                        if e.group != self.group.into() {
                            self.group = e.group.into();
                            changed = true;
                        }
                    }
                    Event::XkbNewKeyboardNotify(_) | Event::XkbMapNotify(_) => changed = true,
                    _ => {}
                }
            }
            self.stale |= changed;
            changed
        }
    }
}
