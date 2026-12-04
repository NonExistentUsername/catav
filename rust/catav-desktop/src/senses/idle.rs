//! How long since the person's last input, for the cat's `ActivityReport` (the Mac's
//! `ActivityMonitor`: any input's idle time and the keyboard's):
//! - **Windows:** `GetLastInputInfo`, the session's last input of any kind ([`IdleReader`] reads
//!   it on the loop's thread: a plain call).
//! - **Linux:** an [`IdleChain`] on a thread of its own ("catav-idle"), read every half second,
//!   its last reading taken by the loop: GNOME's `org.gnome.Mutter.IdleMonitor.GetIdletime`
//!   (Wayland and X11), then the X server's screen saver extension in a real X11 session (Xfce,
//!   Cinnamon, KDE on X11; under XWayland it would see only X11 windows' input), then
//!   `org.freedesktop.ScreenSaver.GetSessionIdleTime` (seconds; not on KDE, whose Wayland one
//!   is broken, KDE bug 449488, and whose X11 one the extension covers). With none, the cat is
//!   told the keyboard's idle for any input too ([`activity`]): the key reader's last key.
//!
//! The keyboard's own idle is always the key reader's (Raw Input, evdev): the last key it read,
//! in a password field and at the lock screen too (a time, never which key).

use catav_core::behavior::senses::stimulus::ActivityReport;
use catav_core::math::min;
use std::time::Duration;

/// After a round in which no source answered, the chain rests this long (seconds) before asking
/// again, so absent services aren't asked twice a second.
pub const RETRY: f64 = 30.0;

/// Something that says how long the session has had no input.
pub trait IdleSource: Send {
    /// Its name, for the probe's log.
    fn name(&self) -> &'static str;
    /// The session's idle time now; `None` if it can't say.
    fn idle(&mut self) -> Option<Duration>;
}

/// An idle time and the source that gave it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct IdleReading {
    /// Seconds.
    pub idle: f64,
    pub source: &'static str,
}

/// Idle sources in order of preference: the first that answers is kept and asked from then on;
/// when it stops answering the others are asked, from the top; after a round where none
/// answers, none is asked for [`RETRY`].
pub struct IdleChain {
    sources: Vec<Box<dyn IdleSource>>,
    current: Option<usize>,
    resting_until: Option<f64>,
}

impl IdleChain {
    pub fn new(sources: Vec<Box<dyn IdleSource>>) -> IdleChain {
        IdleChain {
            sources,
            current: None,
            resting_until: None,
        }
    }

    /// The idle time at `now` (seconds on any steady clock, for the rest), from the first source
    /// that answers; `None` when none does (or the chain rests).
    pub fn read(&mut self, now: f64) -> Option<IdleReading> {
        let mut failed = None;
        if let Some(i) = self.current {
            if let Some(reading) = self.ask(i) {
                return Some(reading);
            }
            self.current = None;
            failed = Some(i);
        } else if self.resting_until.is_some_and(|until| now < until) {
            return None;
        }
        for i in 0..self.sources.len() {
            if Some(i) == failed {
                continue;
            }
            if let Some(reading) = self.ask(i) {
                self.current = Some(i);
                self.resting_until = None;
                return Some(reading);
            }
        }
        self.resting_until = Some(now + RETRY);
        None
    }

    fn ask(&mut self, i: usize) -> Option<IdleReading> {
        let source = &mut self.sources[i];
        let idle = source.idle()?.as_secs_f64();
        Some(IdleReading {
            idle,
            source: source.name(),
        })
    }
}

/// The cat's activity report: `any_input` (a source's idle, seconds) for any input, else the
/// keyboard's; `since_key` (the key reader's last key) for the keyboard, and for any input when
/// it is more recent than the source's reading. Never negative, never not a number.
pub fn activity(any_input: Option<f64>, since_key: f64) -> ActivityReport {
    let clean = |s: f64| if s.is_finite() && s > 0.0 { s } else { 0.0 };
    let keyboard = clean(since_key);
    let any = any_input.map_or(keyboard, |a| min(clean(a), keyboard));
    ActivityReport {
        since_any_input: any,
        since_keyboard: keyboard,
    }
}

/// The Linux sources a session gets, in order ([`IdleChain`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LinuxSource {
    /// GNOME's `org.gnome.Mutter.IdleMonitor`.
    Mutter,
    /// The X server's MIT-SCREEN-SAVER extension.
    XScreenSaver,
    /// `org.freedesktop.ScreenSaver.GetSessionIdleTime`.
    ScreenSaver,
}

/// The sources for a session with these environment values (`XDG_SESSION_TYPE`,
/// `XDG_CURRENT_DESKTOP`, whether `WAYLAND_DISPLAY` and `DISPLAY` are set): Mutter always (it
/// answers only on GNOME); the X screen saver in an X11 session (`x11`, or no session type, no
/// Wayland display and an X display); the freedesktop screen saver but on KDE.
pub fn linux_sources(
    session_type: Option<&str>,
    current_desktop: Option<&str>,
    wayland_display: bool,
    display: bool,
) -> Vec<LinuxSource> {
    let mut sources = vec![LinuxSource::Mutter];
    let x11 = match session_type {
        Some("x11") => true,
        Some("wayland") => false,
        _ => !wayland_display && display,
    };
    if x11 {
        sources.push(LinuxSource::XScreenSaver);
    }
    let kde = current_desktop.is_some_and(|d| d.split(':').any(|n| n.eq_ignore_ascii_case("KDE")));
    if !kde {
        sources.push(LinuxSource::ScreenSaver);
    }
    sources
}

#[cfg(any(windows, target_os = "linux"))]
pub use os::IdleReader;

#[cfg(windows)]
mod os {
    use super::{IdleChain, IdleReading, IdleSource};
    use std::time::{Duration, Instant};
    use windows::Win32::System::SystemInformation::GetTickCount;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

    /// `GetLastInputInfo`: the session's last input, against the tick count.
    struct LastInput;

    impl IdleSource for LastInput {
        fn name(&self) -> &'static str {
            "GetLastInputInfo"
        }

        fn idle(&mut self) -> Option<Duration> {
            let mut info = LASTINPUTINFO {
                cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
                dwTime: 0,
            };
            // SAFETY: plain queries; `info` is sized.
            unsafe {
                if !GetLastInputInfo(&mut info).as_bool() {
                    return None;
                }
                let now = GetTickCount();
                Some(Duration::from_millis(u64::from(
                    now.wrapping_sub(info.dwTime),
                )))
            }
        }
    }

    /// The idle time, read on the loop's thread.
    pub struct IdleReader {
        chain: IdleChain,
        start: Instant,
    }

    impl IdleReader {
        pub fn start() -> IdleReader {
            IdleReader {
                chain: IdleChain::new(vec![Box::new(LastInput)]),
                start: Instant::now(),
            }
        }

        pub fn read(&mut self, now: Instant) -> Option<IdleReading> {
            self.chain
                .read(now.duration_since(self.start).as_secs_f64())
        }
    }
}

#[cfg(target_os = "linux")]
mod os {
    use super::{IdleChain, IdleReading, IdleSource, LinuxSource, linux_sources};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};
    use x11rb::connection::Connection as _;
    use zbus::blocking::Connection;

    /// How often the thread reads.
    const EVERY: Duration = Duration::from_millis(500);
    /// A reading older than this isn't used (the thread is stuck in a call).
    const STALE: Duration = Duration::from_secs(2);
    /// The longest a D-Bus service may take to answer.
    const CALL_TIMEOUT: Duration = Duration::from_millis(500);

    /// A method on the session bus that answers an idle time.
    struct BusIdle {
        name: &'static str,
        destination: &'static str,
        path: &'static str,
        interface: &'static str,
        method: &'static str,
        /// The answer as a duration (Mutter's u64 milliseconds, the screen saver's u32 seconds).
        decode: fn(&zbus::Message) -> Option<Duration>,
        bus: Option<Connection>,
        /// The service was seen running since the last failure (one that isn't is never
        /// called: the call would start it).
        running: bool,
    }

    impl BusIdle {
        fn mutter() -> BusIdle {
            BusIdle {
                name: "Mutter",
                destination: "org.gnome.Mutter.IdleMonitor",
                path: "/org/gnome/Mutter/IdleMonitor/Core",
                interface: "org.gnome.Mutter.IdleMonitor",
                method: "GetIdletime",
                decode: |m| Some(Duration::from_millis(m.body().deserialize::<u64>().ok()?)),
                bus: None,
                running: false,
            }
        }

        fn screensaver() -> BusIdle {
            BusIdle {
                name: "ScreenSaver",
                destination: "org.freedesktop.ScreenSaver",
                path: "/org/freedesktop/ScreenSaver",
                interface: "org.freedesktop.ScreenSaver",
                method: "GetSessionIdleTime",
                decode: |m| {
                    Some(Duration::from_secs(u64::from(
                        m.body().deserialize::<u32>().ok()?,
                    )))
                },
                bus: None,
                running: false,
            }
        }
    }

    impl IdleSource for BusIdle {
        fn name(&self) -> &'static str {
            self.name
        }

        fn idle(&mut self) -> Option<Duration> {
            if self.bus.is_none() {
                self.bus = zbus::blocking::connection::Builder::session()
                    .and_then(|b| b.method_timeout(CALL_TIMEOUT).build())
                    .ok();
            }
            let bus = self.bus.as_ref()?;
            if !self.running {
                let dbus = zbus::blocking::fdo::DBusProxy::new(bus).ok()?;
                let name = zbus::names::BusName::try_from(self.destination).ok()?;
                self.running = dbus.name_has_owner(name).ok()?;
                if !self.running {
                    return None;
                }
            }
            let reply = bus.call_method(
                Some(self.destination),
                self.path,
                Some(self.interface),
                self.method,
                &(),
            );
            match reply {
                Ok(message) => (self.decode)(&message),
                Err(zbus::Error::MethodError(..)) => {
                    self.running = false;
                    None
                }
                Err(_) => {
                    // The bus itself failed: connect again next time.
                    self.bus = None;
                    self.running = false;
                    None
                }
            }
        }
    }

    /// The X server's screen saver extension (`QueryInfo`'s `ms_since_user_input`).
    struct XIdle {
        conn: Option<(x11rb::rust_connection::RustConnection, u32)>,
    }

    impl IdleSource for XIdle {
        fn name(&self) -> &'static str {
            "XScreenSaver"
        }

        fn idle(&mut self) -> Option<Duration> {
            if self.conn.is_none() {
                let (conn, screen) = x11rb::connect(None).ok()?;
                let root = conn.setup().roots.get(screen)?.root;
                self.conn = Some((conn, root));
            }
            let (conn, root) = self.conn.as_ref()?;
            let reply = x11rb::protocol::screensaver::query_info(conn, *root)
                .ok()
                .and_then(|c| c.reply().ok());
            match reply {
                Some(r) => Some(Duration::from_millis(u64::from(r.ms_since_user_input))),
                None => {
                    self.conn = None;
                    None
                }
            }
        }
    }

    /// The chain for this session ([`linux_sources`]).
    fn chain() -> IdleChain {
        let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
        let sources = linux_sources(
            var("XDG_SESSION_TYPE").as_deref(),
            var("XDG_CURRENT_DESKTOP").as_deref(),
            var("WAYLAND_DISPLAY").is_some(),
            var("DISPLAY").is_some(),
        );
        IdleChain::new(
            sources
                .into_iter()
                .map(|s| -> Box<dyn IdleSource> {
                    match s {
                        LinuxSource::Mutter => Box::new(BusIdle::mutter()),
                        LinuxSource::XScreenSaver => Box::new(XIdle { conn: None }),
                        LinuxSource::ScreenSaver => Box::new(BusIdle::screensaver()),
                    }
                })
                .collect(),
        )
    }

    type Latest = Arc<Mutex<Option<(IdleReading, Instant)>>>;

    /// The idle thread's last reading.
    pub struct IdleReader {
        latest: Latest,
    }

    impl IdleReader {
        /// Starts the thread "catav-idle"; it ends with the process. Without a thread, no
        /// source: the keyboard's idle stands in.
        pub fn start() -> IdleReader {
            let latest: Latest = Arc::new(Mutex::new(None));
            let shared = latest.clone();
            let started = std::thread::Builder::new()
                .name("catav-idle".into())
                .spawn(move || {
                    let mut chain = chain();
                    let start = Instant::now();
                    loop {
                        let now = Instant::now();
                        let reading = chain.read(now.duration_since(start).as_secs_f64());
                        if let Ok(mut l) = shared.lock() {
                            *l = reading.map(|r| (r, now));
                        }
                        std::thread::sleep(EVERY);
                    }
                });
            if started.is_err() {
                eprintln!("catav-desktop: no idle thread; the keyboard's idle stands in");
            }
            IdleReader { latest }
        }

        /// The idle time at `now`: the thread's last reading, plus the time since it was taken;
        /// `None` without one, or with one too old.
        pub fn read(&mut self, now: Instant) -> Option<IdleReading> {
            let (reading, at) = (*self.latest.lock().ok()?)?;
            let age = now.saturating_duration_since(at);
            (age <= STALE).then_some(IdleReading {
                idle: reading.idle + age.as_secs_f64(),
                ..reading
            })
        }
    }
}
