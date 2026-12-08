//! The keyboards' evdev devices: finding them, reading their keys on a thread, access.

use super::{Message, access, is_keyboard, sysfs_keyboard};
use crate::keys::KeyboardAccess;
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
