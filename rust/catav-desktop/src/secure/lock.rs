//! The session's lock screen (Task 9's privacy carry): GNOME Shell's and KDE's lock screens run
//! in the session, so evdev goes on reading the keys typed there, the unlock password among
//! them. While the session is locked every key stops at the password gate
//! (`KeyRoute::set_locked`): nothing reaches the brain, the statistics or the pop-ups, the held
//! keys are let go and the cat covers its eyes.
//!
//! - **Linux** ([`LogindLock`]): logind's `LockedHint` on the session's object (the system bus;
//!   the session of `XDG_SESSION_ID`, else of this process, else logind's `auto` alias, which is
//!   resolved to the real object through its `Id`, since logind sends `PropertiesChanged` only
//!   from that), which GNOME and KDE set while locked, followed through `PropertiesChanged`; and
//!   any screen saver's `ActiveChanged` on the session bus (freedesktop, GNOME, Cinnamon, MATE,
//!   Xfce), for lockers that don't set the hint, a saver whose bus name goes away counting as
//!   inactive. Locked while either says so ([`LockReporter`]). Each bus on a thread of its own,
//!   blocked on it between messages; one that closes is looked for again, soon at first, then
//!   less often.
//! - **Windows:** the lock screen is the secure desktop, where Raw Input doesn't reach; the
//!   session's lock notification (`WTS_SESSION_LOCK`) still lets go of the held keys and shuts
//!   the gate until the unlock (`keys::windows`).
//!
//! Only booleans cross from the watchers: no name, title or key.

use std::sync::{Arc, Mutex};

/// A part of the watcher, ready: its bus's rules are in place and its state read.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LockPart {
    /// logind's `LockedHint`.
    Logind,
    /// The screen savers' `ActiveChanged`.
    ScreenSaver,
}

/// What the lock watcher tells the loop.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LockMessage {
    /// The session was locked (`true`) or unlocked.
    Locked(bool),
    /// A part of the watcher is following its source (for tests and logs).
    Ready(LockPart),
}

struct Inner {
    send: Box<dyn FnMut(LockMessage) -> bool + Send>,
    hint: bool,
    saver: bool,
    /// What the loop was last told (unlocked to begin with).
    told: bool,
    open: bool,
}

impl Inner {
    fn send(&mut self, message: LockMessage) {
        if self.open {
            self.open = (self.send)(message);
        }
    }

    fn update(&mut self) -> bool {
        let locked = self.hint || self.saver;
        if locked != self.told {
            self.told = locked;
            self.send(LockMessage::Locked(locked));
        }
        self.open
    }
}

/// The watchers' side of the line to the loop, shared by its threads: it combines logind's hint
/// and the screen savers' state (locked while either says so), sends changes only, and says
/// when the loop is gone (the watchers then end).
#[derive(Clone)]
pub struct LockReporter(Arc<Mutex<Inner>>);

impl LockReporter {
    /// A reporter sending through `send`, which says whether the loop took the message.
    pub fn new(send: impl FnMut(LockMessage) -> bool + Send + 'static) -> LockReporter {
        LockReporter(Arc::new(Mutex::new(Inner {
            send: Box::new(send),
            hint: false,
            saver: false,
            told: false,
            open: true,
        })))
    }

    fn with(&self, f: impl FnOnce(&mut Inner) -> bool) -> bool {
        self.0
            .lock()
            .map(|mut inner| f(&mut inner))
            .unwrap_or(false)
    }

    /// logind's `LockedHint`. False once the loop is gone.
    pub fn hint(&self, on: bool) -> bool {
        self.with(|i| {
            i.hint = on;
            i.update()
        })
    }

    /// A screen saver is active, or none is. False once the loop is gone.
    pub fn screensaver(&self, on: bool) -> bool {
        self.with(|i| {
            i.saver = on;
            i.update()
        })
    }

    /// `part` follows its source. False once the loop is gone.
    pub fn ready(&self, part: LockPart) -> bool {
        self.with(|i| {
            i.send(LockMessage::Ready(part));
            i.open
        })
    }

    /// The loop still takes messages.
    pub fn is_open(&self) -> bool {
        self.with(|i| i.open)
    }
}

/// What watches the lock: it runs on threads of its own ([`spawn_lock`]) until the loop is gone.
pub trait LockSource: Send + 'static {
    fn watch(self, report: LockReporter);
}

/// Starts `source` on the thread "catav-lock", its messages sent through `send` (to the loop).
pub fn spawn_lock<S: LockSource>(
    source: S,
    send: impl FnMut(LockMessage) -> bool + Send + 'static,
) -> std::io::Result<()> {
    let report = LockReporter::new(send);
    std::thread::Builder::new()
        .name("catav-lock".into())
        .spawn(move || source.watch(report))
        .map(drop)
}

#[cfg(target_os = "linux")]
pub use linux::{Bus, LogindLock, SessionRef};

#[cfg(target_os = "linux")]
mod linux {
    use super::{LockPart, LockReporter, LockSource};
    use std::time::Duration;
    use zbus::blocking::fdo::{DBusProxy, PropertiesProxy};
    use zbus::blocking::{Connection, MessageIterator};
    use zbus::message::Type;
    use zbus::names::{BusName, InterfaceName};
    use zbus::proxy::CacheProperties;
    use zbus::zvariant::{OwnedObjectPath, OwnedValue};
    use zbus::{MatchRule, Message};

    const LOGIND: &str = "org.freedesktop.login1";
    const SESSION_INTERFACE: &str = "org.freedesktop.login1.Session";
    /// The screen savers whose `ActiveChanged` says the screen is locked or blanked.
    const SAVERS: [(&str, &str); 5] = [
        (
            "org.freedesktop.ScreenSaver",
            "/org/freedesktop/ScreenSaver",
        ),
        ("org.gnome.ScreenSaver", "/org/gnome/ScreenSaver"),
        ("org.cinnamon.ScreenSaver", "/org/cinnamon/ScreenSaver"),
        ("org.mate.ScreenSaver", "/org/mate/ScreenSaver"),
        ("org.xfce.ScreenSaver", "/org/xfce/ScreenSaver"),
    ];
    const CALL_TIMEOUT: Duration = Duration::from_secs(2);

    /// A bus: the system's or the session's own, or one at an address (tests).
    #[derive(Clone, Debug)]
    pub enum Bus {
        Default,
        Address(String),
    }

    /// Which logind session is ours.
    #[derive(Clone, Debug)]
    pub enum SessionRef {
        /// `XDG_SESSION_ID`.
        Id(String),
        /// This process's (`GetSessionByPID`).
        Pid(u32),
    }

    /// logind's `LockedHint` (on `system`) and the screen savers' `ActiveChanged` (on
    /// `session_bus`).
    pub struct LogindLock {
        pub system: Bus,
        pub session_bus: Bus,
        pub session: SessionRef,
    }

    impl LogindLock {
        /// This session's: the system and session buses, `XDG_SESSION_ID`'s session, else this
        /// process's.
        pub fn new() -> LogindLock {
            let session = match std::env::var("XDG_SESSION_ID") {
                Ok(id) if !id.is_empty() => SessionRef::Id(id),
                _ => SessionRef::Pid(std::process::id()),
            };
            LogindLock {
                system: Bus::Default,
                session_bus: Bus::Default,
                session,
            }
        }
    }

    impl Default for LogindLock {
        fn default() -> LogindLock {
            LogindLock::new()
        }
    }

    fn connect(bus: &Bus, system: bool) -> Option<Connection> {
        let builder = match bus {
            Bus::Address(a) => zbus::blocking::connection::Builder::address(a.as_str()),
            Bus::Default if system => zbus::blocking::connection::Builder::system(),
            Bus::Default => zbus::blocking::connection::Builder::session(),
        };
        builder
            .and_then(|b| b.method_timeout(CALL_TIMEOUT).build())
            .ok()
    }

    /// The wait before looking for a bus again after `failures` looks found none: 2 s doubled,
    /// at most a minute.
    fn retry_after(failures: u32) -> Duration {
        Duration::from_secs(2)
            .saturating_mul(1u32 << failures.min(16))
            .min(Duration::from_secs(60))
    }

    impl LockSource for LogindLock {
        fn watch(self, report: LockReporter) {
            let LogindLock {
                system,
                session_bus,
                session,
            } = self;
            let saver_report = report.clone();
            let savers = std::thread::Builder::new()
                .name("catav-lock-saver".into())
                .spawn(move || {
                    keep_watching(&saver_report, || follow_savers(&session_bus, &saver_report))
                });
            if savers.is_err() {
                eprintln!("catav-desktop: no thread for the screen savers' lock");
            }
            keep_watching(&report, || follow_logind(&system, &session, &report));
        }
    }

    /// Runs `follow` until the loop is gone; each time it ends (the bus closed, or wasn't
    /// there), the source's state is let go and it runs again after a wait.
    fn keep_watching(report: &LockReporter, mut follow: impl FnMut() -> Result<(), &'static str>) {
        let mut failures = 0;
        let mut logged = false;
        while report.is_open() {
            match follow() {
                Ok(()) => failures = 0,
                Err(why) => {
                    if !logged {
                        logged = true;
                        eprintln!(
                            "catav-desktop: the lock screen can't be watched ({why}); trying again"
                        );
                    }
                }
            }
            if !report.is_open() {
                return;
            }
            std::thread::sleep(retry_after(failures));
            failures = failures.saturating_add(1);
        }
    }

    /// The object path logind gives for `session` (`GetSession`, `GetSessionByPID`).
    fn ask_session(bus: &Connection, session: &SessionRef) -> Option<OwnedObjectPath> {
        let (manager, interface) = ("/org/freedesktop/login1", "org.freedesktop.login1.Manager");
        let reply = match session {
            SessionRef::Id(id) => bus.call_method(
                Some(LOGIND),
                manager,
                Some(interface),
                "GetSession",
                &(id.as_str(),),
            ),
            SessionRef::Pid(pid) => bus.call_method(
                Some(LOGIND),
                manager,
                Some(interface),
                "GetSessionByPID",
                &(*pid,),
            ),
        };
        reply
            .ok()
            .and_then(|m| m.body().deserialize::<OwnedObjectPath>().ok())
    }

    /// The session's object path in logind: [`ask_session`]'s, else logind's `auto` alias (the
    /// caller's session, else the user's graphical one).
    fn session_path(bus: &Connection, session: &SessionRef) -> Option<OwnedObjectPath> {
        ask_session(bus, session)
            .or_else(|| OwnedObjectPath::try_from("/org/freedesktop/login1/session/auto").ok())
    }

    /// The session object's own path for `path`: logind's `auto` (and `self`) are aliases that
    /// answer calls but never send `PropertiesChanged`, which comes from the real object
    /// (`…/session/_3<id>`), so the alias's `Id` is asked and `GetSession(Id)` gives the path the
    /// rule must name. `path` itself if logind doesn't say.
    fn real_session_path(bus: &Connection, path: OwnedObjectPath) -> OwnedObjectPath {
        let id = PropertiesProxy::builder(bus)
            .destination(LOGIND)
            .and_then(|b| b.path(path.clone()))
            .map(|b| b.cache_properties(CacheProperties::No))
            .and_then(|b| b.build())
            .ok()
            .and_then(|p| {
                let interface = InterfaceName::try_from(SESSION_INTERFACE).ok()?;
                String::try_from(p.get(interface, "Id").ok()?).ok()
            });
        id.and_then(|id| ask_session(bus, &SessionRef::Id(id)))
            .unwrap_or(path)
    }

    /// Follows logind's `LockedHint` until the bus closes (`Ok`) or can't be followed.
    fn follow_logind(
        system: &Bus,
        session: &SessionRef,
        report: &LockReporter,
    ) -> Result<(), &'static str> {
        let bus = connect(system, true).ok_or("no system bus")?;
        let path = session_path(&bus, session).ok_or("no logind session")?;
        let path = real_session_path(&bus, path);
        // The stream first, so nothing sent after the rule is missed.
        let messages = MessageIterator::from(&bus);
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(LOGIND)
            .and_then(|b| b.path(path.clone()))
            .and_then(|b| b.interface("org.freedesktop.DBus.Properties"))
            .and_then(|b| b.member("PropertiesChanged"))
            .map(|b| b.build())
            .map_err(|_| "a bad match rule")?;
        let dbus = DBusProxy::new(&bus).map_err(|_| "the system bus didn't answer")?;
        dbus.add_match_rule(rule)
            .map_err(|_| "the system bus refused the rule")?;
        let properties = PropertiesProxy::builder(&bus)
            .destination(LOGIND)
            .and_then(|b| b.path(path.clone()))
            .map(|b| b.cache_properties(CacheProperties::No))
            .and_then(|b| b.build())
            .map_err(|_| "no logind session")?;
        let interface = InterfaceName::try_from(SESSION_INTERFACE).map_err(|_| "a bad name")?;
        let locked = properties
            .get(interface, "LockedHint")
            .ok()
            .and_then(|v| bool::try_from(v).ok())
            .ok_or("logind has no LockedHint")?;
        if !report.hint(locked) || !report.ready(LockPart::Logind) {
            return Ok(());
        }
        for message in messages {
            let Ok(message) = message else {
                break;
            };
            if let Some(on) = locked_hint_change(&message, &path)
                && !report.hint(on)
            {
                return Ok(());
            }
        }
        // The bus closed: no lock known until it's back.
        report.hint(false);
        Ok(())
    }

    /// The `LockedHint` a `PropertiesChanged` of the session's object says, if it says one.
    fn locked_hint_change(message: &Message, path: &OwnedObjectPath) -> Option<bool> {
        let header = message.header();
        if message.message_type() != Type::Signal
            || header.member()?.as_str() != "PropertiesChanged"
            || header.path()?.as_str() != path.as_str()
        {
            return None;
        }
        let (interface, changed, _): (
            String,
            std::collections::HashMap<String, OwnedValue>,
            Vec<String>,
        ) = message.body().deserialize().ok()?;
        if interface != SESSION_INTERFACE {
            return None;
        }
        bool::try_from(changed.get("LockedHint")?.clone()).ok()
    }

    /// Follows the screen savers' `ActiveChanged` until the bus closes (`Ok`) or can't be
    /// followed. Each one's state is asked at start (those that are there answer).
    fn follow_savers(session_bus: &Bus, report: &LockReporter) -> Result<(), &'static str> {
        let bus = connect(session_bus, false).ok_or("no session bus")?;
        let messages = MessageIterator::from(&bus);
        let dbus = DBusProxy::new(&bus).map_err(|_| "the session bus didn't answer")?;
        for (interface, _) in SAVERS {
            let rule = MatchRule::builder()
                .msg_type(Type::Signal)
                .interface(interface)
                .and_then(|b| b.member("ActiveChanged"))
                .map(|b| b.build())
                .map_err(|_| "a bad match rule")?;
            dbus.add_match_rule(rule)
                .map_err(|_| "the session bus refused the rules")?;
            // Its bus name going away (the process died while active): no longer active.
            let gone = MatchRule::builder()
                .msg_type(Type::Signal)
                .sender("org.freedesktop.DBus")
                .and_then(|b| b.interface("org.freedesktop.DBus"))
                .and_then(|b| b.member("NameOwnerChanged"))
                .and_then(|b| b.arg(0, interface))
                .map(|b| b.build())
                .map_err(|_| "a bad match rule")?;
            dbus.add_match_rule(gone)
                .map_err(|_| "the session bus refused the rules")?;
        }
        // Each running saver's own state (one not running isn't asked: the call would start it);
        // one active at start counts.
        let mut active = [false; SAVERS.len()];
        for (i, (interface, path)) in SAVERS.into_iter().enumerate() {
            let running = BusName::try_from(interface)
                .ok()
                .and_then(|name| dbus.name_has_owner(name).ok())
                .unwrap_or(false);
            if !running {
                continue;
            }
            let reply = bus.call_method(Some(interface), path, Some(interface), "GetActive", &());
            active[i] = reply
                .ok()
                .and_then(|m| m.body().deserialize::<bool>().ok())
                .unwrap_or(false);
        }
        if !report.screensaver(active.iter().any(|a| *a)) || !report.ready(LockPart::ScreenSaver) {
            return Ok(());
        }
        for message in messages {
            let Ok(message) = message else {
                break;
            };
            let Some((i, on)) = active_change(&message).or_else(|| saver_gone(&message)) else {
                continue;
            };
            active[i] = on;
            if !report.screensaver(active.iter().any(|a| *a)) {
                return Ok(());
            }
        }
        report.screensaver(false);
        Ok(())
    }

    /// The saver whose bus name a `NameOwnerChanged` says has no owner any more, as inactive.
    fn saver_gone(message: &Message) -> Option<(usize, bool)> {
        let header = message.header();
        if message.message_type() != Type::Signal || header.member()?.as_str() != "NameOwnerChanged"
        {
            return None;
        }
        let (name, _, owner): (String, String, String) = message.body().deserialize().ok()?;
        let i = SAVERS.iter().position(|(saver, _)| *saver == name)?;
        owner.is_empty().then_some((i, false))
    }

    /// Which saver an `ActiveChanged` is from, and what it says.
    fn active_change(message: &Message) -> Option<(usize, bool)> {
        let header = message.header();
        if message.message_type() != Type::Signal || header.member()?.as_str() != "ActiveChanged" {
            return None;
        }
        let interface = header.interface()?;
        let i = SAVERS
            .iter()
            .position(|(name, _)| *name == interface.as_str())?;
        let on: bool = message.body().deserialize().ok()?;
        Some((i, on))
    }
}
