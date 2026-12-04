//! The senses the app polls every half second, as the Mac's `pollActivity` does: how long since
//! the person's last input (the cat dozes, and greets them back), the local time and its zone's
//! city (night, seasons), and a gap in the wall clock that says the computer slept (Welcome
//! back). The OS readers stand behind small pure parts, tested here on any OS.

use catav_core::modules::welcome_back::welcome_back_fact::MacSlept;
use catav_desktop::senses::idle::{IdleChain, IdleSource, RETRY, activity};
use catav_desktop::senses::time::{
    offset_from_bias, region_from_locale, windows_zone_rows, windows_zone_to_iana, zone_from_link,
    zone_from_tz,
};
use catav_desktop::senses::{Housekeeping, SLEEP_GAP, WakeGap};
use catav_shell::local_time::ZoneTable;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// An idle source the test scripts: each read takes the next answer (the last one repeats), and
/// counts itself.
struct Scripted {
    name: &'static str,
    answers: Vec<Option<Duration>>,
    reads: Arc<Mutex<u32>>,
}

impl Scripted {
    fn new(name: &'static str, answers: Vec<Option<Duration>>) -> (Scripted, Arc<Mutex<u32>>) {
        let reads = Arc::new(Mutex::new(0));
        let source = Scripted {
            name,
            answers,
            reads: reads.clone(),
        };
        (source, reads)
    }
}

impl IdleSource for Scripted {
    fn name(&self) -> &'static str {
        self.name
    }

    fn idle(&mut self) -> Option<Duration> {
        let mut reads = self.reads.lock().unwrap();
        let i = (*reads as usize).min(self.answers.len() - 1);
        *reads += 1;
        self.answers[i]
    }
}

fn secs(s: u64) -> Option<Duration> {
    Some(Duration::from_secs(s))
}

/// Linux's chain (GNOME's Mutter, then the X server's screen saver in an X11 session, then the
/// freedesktop screen saver): when no source answers (KDE on Wayland, a desktop without any),
/// the cat is told the time since the keyboard's last key, which the key reader knows, for any
/// input too: keyboard-only idle. Sources are asked in order, the first that answers is kept,
/// and after a round where none answers they rest for `RETRY` before being asked again. One
/// that answers is taken for any input, the key reader's for the keyboard.
#[test]
fn idle_falls_back_to_keyboard_only() {
    let (mutter, mutter_reads) = Scripted::new("Mutter", vec![None]);
    let (saver, saver_reads) = Scripted::new("ScreenSaver", vec![None]);
    let mut chain = IdleChain::new(vec![Box::new(mutter), Box::new(saver)]);
    assert_eq!(chain.read(0.0), None);
    assert_eq!(
        (*mutter_reads.lock().unwrap(), *saver_reads.lock().unwrap()),
        (1, 1)
    );
    // Keyboard only: the last key 12 s ago, for both.
    let report = activity(None, 12.0);
    assert_eq!(
        (report.since_any_input, report.since_keyboard),
        (12.0, 12.0)
    );
    // Resting: nobody is asked until RETRY has passed.
    assert_eq!(chain.read(0.5), None);
    assert_eq!(chain.read(RETRY - 0.1), None);
    assert_eq!(*mutter_reads.lock().unwrap(), 1);
    assert_eq!(chain.read(RETRY + 0.1), None);
    assert_eq!(*mutter_reads.lock().unwrap(), 2);

    // The second source answers: it's kept, the first isn't asked again while it does.
    let (mutter, mutter_reads) = Scripted::new("Mutter", vec![None]);
    let (saver, saver_reads) = Scripted::new("ScreenSaver", vec![secs(3), secs(4), None, secs(9)]);
    let mut chain = IdleChain::new(vec![Box::new(mutter), Box::new(saver)]);
    let read = chain.read(0.0).unwrap();
    assert_eq!((read.idle, read.source), (3.0, "ScreenSaver"));
    assert_eq!(chain.read(0.5).unwrap().idle, 4.0);
    assert_eq!(*mutter_reads.lock().unwrap(), 1);
    // It stops answering: the others are asked, from the top, then the chain rests.
    assert_eq!(chain.read(1.0), None);
    assert_eq!(*mutter_reads.lock().unwrap(), 2);
    assert_eq!(
        *saver_reads.lock().unwrap(),
        3,
        "not asked twice in a round"
    );
    assert_eq!(chain.read(1.5), None);
    assert_eq!(chain.read(1.0 + RETRY).unwrap().idle, 9.0);

    // A source's idle is any input's; the keyboard's is the key reader's. A key the reader saw
    // after the source's reading counts for any input too.
    let report = activity(Some(30.0), 45.0);
    assert_eq!(
        (report.since_any_input, report.since_keyboard),
        (30.0, 45.0)
    );
    let report = activity(Some(30.0), 2.0);
    assert_eq!((report.since_any_input, report.since_keyboard), (2.0, 2.0));
    // Nothing negative or not a number reaches the cat.
    let report = activity(Some(f64::NAN), -1.0);
    assert_eq!((report.since_any_input, report.since_keyboard), (0.0, 0.0));
}

/// The cat's clock stops while the computer sleeps (the Mac's `MacSlept` says how long): between
/// two half-second ticks the wall clock moved more than a minute, so the computer slept that
/// long. Normal ticks, a late tick under a minute, and the clock set back say nothing.
#[test]
fn wake_gap_sends_slept() {
    let mut gap = WakeGap::new();
    assert_eq!(
        gap.tick(1_000.0),
        None,
        "the first tick has nothing to compare"
    );
    assert_eq!(gap.tick(1_000.5), None);
    assert_eq!(gap.tick(1_001.0), None);
    // Asleep for five minutes.
    assert_eq!(gap.tick(1_301.0), Some(MacSlept { duration: 300.0 }));
    assert_eq!(gap.tick(1_301.5), None);
    // A busy loop's late tick, under the threshold.
    assert_eq!(gap.tick(1_301.5 + SLEEP_GAP), None);
    // Over it.
    let t = 1_301.5 + SLEEP_GAP + SLEEP_GAP + 0.5;
    assert_eq!(
        gap.tick(t),
        Some(MacSlept {
            duration: SLEEP_GAP + 0.5
        })
    );
    // The clock set back an hour: not a sleep, and the next tick measures from there.
    assert_eq!(gap.tick(t - 3_600.0), None);
    assert_eq!(gap.tick(t - 3_599.5), None);
    // A clock that isn't one is ignored.
    assert_eq!(gap.tick(f64::NAN), None);
    assert_eq!(gap.tick(t - 3_599.0), None);
}

/// The half-second tick drives the Mac's other timers: every 4th tick (2 s) samples the typing
/// speed and looks at the displays, every 60th (30 s) saves the statistics and reads bedtime;
/// both at the first tick, so a start-up is placed and knows bedtime at once.
#[test]
fn housekeeping_follows_the_macs_timers() {
    let mut h = Housekeeping::new();
    let dues: Vec<(bool, bool)> = (0..121)
        .map(|_| {
            let due = h.tick();
            (due.every_2s, due.every_30s)
        })
        .collect();
    assert_eq!(dues[0], (true, true));
    assert_eq!(dues[1], (false, false));
    assert_eq!(dues[4], (true, false));
    assert_eq!(dues[60], (true, true));
    assert_eq!(dues[120], (true, true));
    assert_eq!(dues.iter().filter(|d| d.0).count(), 31);
    assert_eq!(dues.iter().filter(|d| d.1).count(), 3);
}

/// Task 2's carry: Windows names its time zones its own way (`FLE Standard Time`); the city the
/// cat places night by comes from the IANA id, by the CLDR's table bundled with the app,
/// territory first (the person's region), else the zone's default. Every id it gives is in the
/// bundled `zone.tab`, but the `Etc/` ones, which have no city.
#[test]
fn windows_zone_maps_to_iana() {
    let iana = |name, region| windows_zone_to_iana(name, region);
    assert_eq!(iana("FLE Standard Time", Some("UA")), Some("Europe/Kyiv"));
    assert_eq!(
        iana("FLE Standard Time", Some("FI")),
        Some("Europe/Helsinki")
    );
    assert_eq!(iana("W. Europe Standard Time", None), Some("Europe/Berlin"));
    assert_eq!(
        iana("W. Europe Standard Time", Some("NL")),
        Some("Europe/Amsterdam")
    );
    // A region the zone has no row for: its default.
    assert_eq!(
        iana("W. Europe Standard Time", Some("US")),
        Some("Europe/Berlin")
    );
    assert_eq!(iana("India Standard Time", None), Some("Asia/Kolkata"));
    assert_eq!(
        iana("Eastern Standard Time", Some("CA")),
        Some("America/Toronto")
    );
    assert_eq!(
        iana("Central European Standard Time", None),
        Some("Europe/Warsaw")
    );
    assert_eq!(
        iana("Pacific Standard Time", None),
        Some("America/Los_Angeles")
    );
    assert_eq!(iana("Tokyo Standard Time", Some("jp")), Some("Asia/Tokyo"));
    assert_eq!(iana("UTC", None), Some("Etc/UTC"));
    assert_eq!(iana("Nowhere Standard Time", None), None);
    assert_eq!(iana("", Some("UA")), None);

    let table = ZoneTable::bundled();
    let rows: Vec<_> = windows_zone_rows().collect();
    assert!(rows.len() > 300, "{}", rows.len());
    let defaults = rows.iter().filter(|r| r.1 == "001").count();
    assert!(defaults > 130, "{defaults}");
    for (windows, territory, id) in &rows {
        assert!(
            id.starts_with("Etc/") || table.lookup(id).is_some(),
            "{windows} / {territory} -> {id} has no city"
        );
    }
    // Kyiv's city, from the id.
    let kyiv = table.lookup("Europe/Kyiv").unwrap();
    assert!((kyiv.latitude - 50.43).abs() < 0.01 && (kyiv.longitude - 30.52).abs() < 0.01);
}

/// Windows' offset from UTC is the zone's bias (minutes, UTC = local + bias) with the standard
/// or daylight bias the zone is in now; daylight saving is the latter.
#[test]
fn windows_offset_from_the_bias() {
    // Kyiv: bias -120, daylight -60.
    assert_eq!(offset_from_bias(-120, 0, -60, 1), (7_200.0, false));
    assert_eq!(offset_from_bias(-120, 0, -60, 2), (10_800.0, true));
    // No daylight saving known: the bias alone.
    assert_eq!(offset_from_bias(-120, 0, -60, 0), (7_200.0, false));
    // New York in summer: bias 300, daylight -60: UTC-4.
    assert_eq!(offset_from_bias(300, 0, -60, 2), (-14_400.0, true));
    // India: UTC+5:30.
    assert_eq!(offset_from_bias(-330, 0, 0, 1), (19_800.0, false));
}

/// Linux's zone id: the `/etc/localtime` link's target past `zoneinfo/` (the `posix/` and
/// `right/` trees too), or `TZ` (`:Europe/Kyiv`, a zone file's path, a bare id), not a POSIX
/// rule (`EST5EDT`), which names no city.
#[test]
fn zone_ids_from_the_link_and_tz() {
    let link = |s| zone_from_link(s);
    assert_eq!(
        link("/usr/share/zoneinfo/Europe/Kyiv").as_deref(),
        Some("Europe/Kyiv")
    );
    assert_eq!(
        link("../usr/share/zoneinfo/America/New_York").as_deref(),
        Some("America/New_York")
    );
    assert_eq!(
        link("/usr/share/zoneinfo/posix/Europe/Kyiv").as_deref(),
        Some("Europe/Kyiv")
    );
    assert_eq!(
        link("/usr/share/zoneinfo/right/Asia/Tokyo").as_deref(),
        Some("Asia/Tokyo")
    );
    assert_eq!(link("/usr/share/zoneinfo/UTC").as_deref(), Some("UTC"));
    assert_eq!(
        link("/var/db/timezone/zoneinfo/America/Argentina/Buenos_Aires").as_deref(),
        Some("America/Argentina/Buenos_Aires")
    );
    assert_eq!(link("/etc/localtime.bak"), None);
    assert_eq!(link("/usr/share/zoneinfo/"), None);
    assert_eq!(link("/usr/share/zoneinfo/../../etc/passwd"), None);

    let tz = |s| zone_from_tz(s);
    assert_eq!(tz(":Europe/Kyiv").as_deref(), Some("Europe/Kyiv"));
    assert_eq!(tz("Europe/Kyiv").as_deref(), Some("Europe/Kyiv"));
    assert_eq!(
        tz(":/usr/share/zoneinfo/Asia/Tokyo").as_deref(),
        Some("Asia/Tokyo")
    );
    assert_eq!(
        tz("Europe/Kyiv\n").as_deref(),
        Some("Europe/Kyiv"),
        "/etc/timezone"
    );
    assert_eq!(tz("UTC").as_deref(), Some("UTC"));
    assert_eq!(tz("EST5EDT"), None);
    assert_eq!(tz("<+03>-3"), None);
    assert_eq!(tz(""), None);
    assert_eq!(tz("Europe/../etc"), None);
}

/// The region the hemisphere comes from (the Mac's `Locale.current.region`): the territory of
/// the locale (`LC_ALL`, `LC_TIME`, `LANG` on Linux; the user's locale name on Windows).
#[test]
fn region_from_the_locale() {
    let region = |s| region_from_locale(s);
    assert_eq!(region("en_AU.UTF-8").as_deref(), Some("AU"));
    assert_eq!(region("de_DE@euro").as_deref(), Some("DE"));
    assert_eq!(region("sr_RS.UTF-8@latin").as_deref(), Some("RS"));
    assert_eq!(region("pt_BR").as_deref(), Some("BR"));
    assert_eq!(region("en-US").as_deref(), Some("US"));
    assert_eq!(region("zh-Hans-CN").as_deref(), Some("CN"));
    assert_eq!(region("es-419"), None);
    assert_eq!(region("C"), None);
    assert_eq!(region("C.UTF-8"), None);
    assert_eq!(region("POSIX"), None);
    assert_eq!(region("en"), None);
    assert_eq!(region(""), None);
}
