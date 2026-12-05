//! The senses the app reads every half second, as the Mac's `AppModel.pollActivity` does, and
//! the timers that ride on that tick (`startTimers`: 2 s, 30 s):
//! - [`idle`]: how long since the person's last input → `ActivityReport`;
//! - [`time`]: the local time and the zone's city → `LocalTime`;
//! - a gap of more than [`SLEEP_GAP`] in the wall clock between two ticks: the computer slept
//!   that long ([`WakeGap`]) → `MacSlept { duration }` (the Mac is told by its wake
//!   notification; the cat's clock stops while it sleeps, so it greets the person back);
//! - [`Housekeeping`]: every 4th tick (2 s) the typing speed's sample and the displays' look,
//!   every 60th (30 s) the statistics' save and bedtime; both at the first tick.
//!
//! [`Senses`] reads them for the loop at each tick (Windows and Linux).

pub mod idle;
pub mod time;

use catav_core::modules::welcome_back::welcome_back_fact::MacSlept;

/// The loop's tick, in seconds (the Mac's poll).
pub const TICK: f64 = 0.5;

/// A gap of more than this between two ticks (seconds of wall clock) is a sleep.
pub const SLEEP_GAP: f64 = 60.0;

/// The wall clock at each tick: a gap of more than [`SLEEP_GAP`] since the last tick says the
/// computer slept that long. The clock set back (or one that isn't a number) says nothing, and
/// the next tick measures from there.
#[derive(Clone, Copy, Default, Debug)]
pub struct WakeGap {
    last: Option<f64>,
}

impl WakeGap {
    pub fn new() -> WakeGap {
        WakeGap::default()
    }

    /// A tick at `wall` (seconds since the epoch): the sleep it ends, if it ends one.
    pub fn tick(&mut self, wall: f64) -> Option<MacSlept> {
        if !wall.is_finite() {
            return None;
        }
        let last = self.last.replace(wall)?;
        let gap = wall - last;
        (gap > SLEEP_GAP).then_some(MacSlept { duration: gap })
    }
}

/// What a tick has due besides the senses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Due {
    /// The 2 s timer: the typing speed's sample, the displays.
    pub every_2s: bool,
    /// The 30 s timer: the statistics' save, bedtime, the zone.
    pub every_30s: bool,
}

/// Counts the ticks for the 2 s and 30 s timers.
#[derive(Clone, Copy, Default, Debug)]
pub struct Housekeeping {
    ticks: u64,
}

impl Housekeeping {
    pub fn new() -> Housekeeping {
        Housekeeping::default()
    }

    /// One tick: what's due.
    pub fn tick(&mut self) -> Due {
        let n = self.ticks;
        self.ticks += 1;
        Due {
            every_2s: n.is_multiple_of(4),
            every_30s: n.is_multiple_of(60),
        }
    }
}

#[cfg(any(windows, target_os = "linux"))]
pub use os::{Reading, Senses};

#[cfg(any(windows, target_os = "linux"))]
mod os {
    use super::idle::{IdleReader, activity};
    use super::time::TimeSense;
    use super::{Due, Housekeeping, TICK, WakeGap};
    use catav_core::behavior::senses::local_time::LocalTime;
    use catav_core::behavior::senses::stimulus::ActivityReport;
    use catav_core::modules::welcome_back::welcome_back_fact::MacSlept;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    /// A tick's readings, for the loop to send the cat in this order.
    pub struct Reading {
        pub slept: Option<MacSlept>,
        pub activity: ActivityReport,
        pub local_time: Option<LocalTime>,
        pub due: Due,
        /// Where the idle time came from ("keyboard" when no source answered).
        pub idle_source: &'static str,
    }

    /// The senses and their tick.
    pub struct Senses {
        idle: IdleReader,
        time: TimeSense,
        wake: WakeGap,
        housekeeping: Housekeeping,
        /// The key reader's last key (any key, wherever it went).
        last_key: Option<Instant>,
        started: Instant,
        next: Instant,
    }

    impl Senses {
        /// The senses from `now`, the first tick due at once.
        pub fn new(now: Instant) -> Senses {
            Senses {
                idle: IdleReader::start(),
                time: TimeSense::new(),
                wake: WakeGap::new(),
                housekeeping: Housekeeping::new(),
                last_key: None,
                started: now,
                next: now,
            }
        }

        /// When the next tick is due.
        pub fn next(&self) -> Instant {
            self.next
        }

        /// The next tick is due now: a setting changed, and a sense may want reading.
        pub fn tick_soon(&mut self, now: Instant) {
            self.next = self.next.min(now);
        }

        /// The key reader read a key at `now`.
        pub fn key(&mut self, now: Instant) {
            self.last_key = Some(now);
        }

        /// A tick at `now` if one is due.
        pub fn tick(&mut self, now: Instant) -> Option<Reading> {
            if now < self.next {
                return None;
            }
            let period = Duration::from_secs_f64(TICK);
            self.next += period;
            if self.next <= now {
                self.next = now + period;
            }
            let wall = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(f64::NAN, |d| d.as_secs_f64());
            let slept = self.wake.tick(wall);
            let due = self.housekeeping.tick();
            if due.every_30s {
                self.time.refresh();
            }
            let since_key = now
                .duration_since(self.last_key.unwrap_or(self.started))
                .as_secs_f64();
            let idle = self.idle.read(now);
            Some(Reading {
                slept,
                activity: activity(idle.map(|r| r.idle), since_key),
                local_time: self.time.now(),
                due,
                idle_source: idle.map_or("keyboard", |r| r.source),
            })
        }

        /// Whether the zone's city is known (for the probe's log).
        pub fn has_city(&self) -> bool {
            self.time.has_city()
        }

        /// The time zone's IANA id, as the time sense last resolved it.
        pub fn zone(&self) -> Option<&str> {
            self.time.zone()
        }
    }
}
