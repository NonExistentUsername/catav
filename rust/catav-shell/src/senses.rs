//! The polled senses: `SenseLoop` (a port of `MacShell/Senses/SenseLoop.swift`, its rules
//! exactly), the battery's change rule (`Catav/Input/BatterySensor.swift`) and its sense as the
//! Mac declares it (`Catav/App/AppModel.swift` `makeSenses`), and which senses the settings want
//! (moved from `catav-ffi`'s `senses.rs`). The sensors themselves are the shell's; this decides
//! when to read them and what reaches the cat.

use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::senses::stimulus::Stimulus;
use catav_core::modules::battery::battery_fact::BatteryChanged;
use catav_core::modules::battery::battery_module::BatteryModule;
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::modules::music::music_module::MusicModule;
use catav_core::modules::popcorn::video_playing_changed::VideoSense;

/// How often to tick the loop, in seconds (and on every settings change).
pub const TICK: f64 = 0.5;

/// Something the shell reads for the cat (the battery, the keyboard backlight, …). A closure
/// `FnMut() -> R` is one.
pub trait Sensor {
    type Reading;
    fn read(&mut self) -> Self::Reading;
}

impl<R, F: FnMut() -> R> Sensor for F {
    type Reading = R;
    fn read(&mut self) -> R {
        self()
    }
}

/// Whether the cat wants a sense now, from the options and whether the cat is on screen.
pub type Wanted = Box<dyn Fn(&ModuleSettings, bool) -> bool>;
/// Whether a reading is worth sending, given the last one sent (`None`: none since the sense
/// became wanted).
pub type Changed<R> = Box<dyn Fn(Option<&R>, &R) -> bool>;
/// The stimulus a reading sends.
pub type ToStimulus<R> = Box<dyn Fn(&R) -> Box<dyn Stimulus>>;

/// A polled sense, declared once (Swift's `PolledSense`, its reader passed to
/// [`SenseLoop::add`]): when the cat wants it, how often to read it, what to send on a change,
/// and what (if anything) to send when it stops being wanted.
pub struct PolledSense<R> {
    /// Loop ticks between reads while wanted.
    pub every: u32,
    pub wanted: Wanted,
    /// By default, any difference.
    pub changed: Changed<R>,
    pub stimulus: ToStimulus<R>,
    /// Sent when the sense stops being wanted, if the last reading sent was something else.
    pub off_reading: Option<R>,
}

impl<R: PartialEq + 'static> PolledSense<R> {
    /// A sense read every `every` ticks while `wanted`, sending `stimulus` for each reading that
    /// differs from the last sent, with no off reading.
    pub fn new(
        every: u32,
        wanted: impl Fn(&ModuleSettings, bool) -> bool + 'static,
        stimulus: impl Fn(&R) -> Box<dyn Stimulus> + 'static,
    ) -> PolledSense<R> {
        PolledSense {
            every,
            wanted: Box::new(wanted),
            changed: Box::new(|old, new| old != Some(new)),
            stimulus: Box::new(stimulus),
            off_reading: None,
        }
    }

    /// The same, a reading worth sending when `changed(last sent, reading)` says so.
    pub fn with_changed(mut self, changed: impl Fn(Option<&R>, &R) -> bool + 'static) -> Self {
        self.changed = Box::new(changed);
        self
    }

    /// The same, sending `off` when it stops being wanted (unless `off` was the last sent).
    pub fn with_off_reading(mut self, off: R) -> Self {
        self.off_reading = Some(off);
        self
    }
}

/// One sense in the loop: its declaration, its sensor and its state.
trait Polled {
    fn tick(
        &mut self,
        settings: &ModuleSettings,
        on_screen: bool,
        out: &mut Vec<Box<dyn Stimulus>>,
    );
}

struct Entry<S: Sensor> {
    sense: PolledSense<S::Reading>,
    sensor: S,
    /// The last reading sent since the sense became wanted.
    last: Option<S::Reading>,
    was_wanted: bool,
    since_read: u32,
}

impl<S: Sensor> Polled for Entry<S>
where
    S::Reading: PartialEq,
{
    fn tick(
        &mut self,
        settings: &ModuleSettings,
        on_screen: bool,
        out: &mut Vec<Box<dyn Stimulus>>,
    ) {
        let wanted = (self.sense.wanted)(settings, on_screen);
        let was_wanted = std::mem::replace(&mut self.was_wanted, wanted);
        if !wanted {
            if was_wanted
                && let (Some(off), Some(last)) = (&self.sense.off_reading, &self.last)
                && last != off
            {
                out.push((self.sense.stimulus)(off));
            }
            self.last = None;
            return;
        }
        self.since_read = self.since_read.saturating_add(1);
        if was_wanted && self.since_read < self.sense.every {
            return;
        }
        self.since_read = 0;
        let reading = self.sensor.read();
        if (self.sense.changed)(self.last.as_ref(), &reading) {
            out.push((self.sense.stimulus)(&reading));
            self.last = Some(reading);
        }
    }
}

/// Runs the app's polled senses: each is read only while wanted (every `every` ticks, and at
/// once when it becomes wanted), only changes reach the cat, and a sense that stops being wanted
/// sends its off reading (if it has one) and forgets its last, so the next read always reports.
#[derive(Default)]
pub struct SenseLoop {
    senses: Vec<Box<dyn Polled>>,
}

impl SenseLoop {
    pub fn new() -> SenseLoop {
        SenseLoop::default()
    }

    /// Adds `sense`, read from `sensor`.
    pub fn add<S>(&mut self, sense: PolledSense<S::Reading>, sensor: S)
    where
        S: Sensor + 'static,
        S::Reading: PartialEq + 'static,
    {
        self.senses.push(Box::new(Entry {
            sense,
            sensor,
            last: None,
            was_wanted: false,
            since_read: 0,
        }));
    }

    /// One step: call every [`TICK`] seconds, and when the settings change. Returns what to send
    /// the cat, in the senses' order.
    pub fn tick(
        &mut self,
        settings: &ModuleSettings,
        cat_on_screen: bool,
    ) -> Vec<Box<dyn Stimulus>> {
        let mut out = vec![];
        for sense in &mut self.senses {
            sense.tick(settings, cat_on_screen, &mut out);
        }
        out
    }
}

// MARK: - The battery

/// The internal battery's level (0 … 1; `None`: no battery) and whether it's on the charger.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct BatteryReading {
    pub level: Option<f64>,
    pub charging: bool,
}

/// `BatteryReading.changed`: worth telling the cat, a whole percent's change, the charger going
/// in or out, or the battery appearing or going (and any first reading).
pub fn battery_changed(old: Option<&BatteryReading>, new: &BatteryReading) -> bool {
    let Some(old) = old else {
        return true;
    };
    if old.charging != new.charging || old.level.is_none() != new.level.is_none() {
        return true;
    }
    (old.level.unwrap_or(0.0) - new.level.unwrap_or(0.0)).abs() >= 0.01
}

/// The battery, as the Mac reads it: every 60 ticks (30 s) while the feature is on, whole-percent
/// changes and the charger only, as `BatteryChanged`; when the feature goes off, "no battery",
/// so the next reading is a fresh baseline.
pub fn battery_sense() -> PolledSense<BatteryReading> {
    PolledSense::new(
        60,
        |settings, _| settings.is_on(&BatteryModule),
        |r: &BatteryReading| -> Box<dyn Stimulus> {
            Box::new(BatteryChanged {
                level: r.level,
                charging: r.charging,
            })
        },
    )
    .with_changed(battery_changed)
    .with_off_reading(BatteryReading {
        level: None,
        charging: false,
    })
}

// MARK: - Headphones

/// How an output device is connected (`HeadphonesDetection.Transport`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Transport {
    BuiltIn,
    Bluetooth,
    Usb,
    Other,
}

/// Words in a device's name that mean it's worn.
const WORN_WORDS: [&str; 5] = ["headset", "headphone", "earphone", "earbud", "airpods"];

fn named_worn(name: &str) -> bool {
    let name = name.to_lowercase();
    WORN_WORDS.iter().any(|word| name.contains(word))
}

/// `HeadphonesDetection.isHeadphones`: "the sound goes to headphones" from the output device's
/// kind and name. Built-in: the headphone jack, whether reported as a data source or as its own
/// device ("External Headphones"). Bluetooth: always (a Bluetooth speaker counts too). USB: by
/// name. Anything else (HDMI, AirPlay, ...): no.
pub fn is_headphones(transport: Transport, data_source_is_headphones: bool, name: &str) -> bool {
    match transport {
        Transport::BuiltIn => data_source_is_headphones || named_worn(name),
        Transport::Bluetooth => true,
        Transport::Usb => named_worn(name),
        Transport::Other => false,
    }
}

// MARK: - What the settings want

/// Which senses the settings want read. Whether the cat is on screen, which video and music also
/// need, is the shell's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SensesWanted {
    /// `KeyboardBacklightModule::wants_readings`.
    pub backlight: bool,
    /// `VideoSense::wanted`.
    pub video: bool,
    /// The Battery switch.
    pub battery: bool,
    /// The Music switch.
    pub music: bool,
}

/// Which senses `settings` want read.
pub fn senses_wanted(settings: &ModuleSettings) -> SensesWanted {
    SensesWanted {
        backlight: KeyboardBacklightModule::wants_readings(settings),
        video: VideoSense::wanted(settings),
        battery: settings.is_on(&BatteryModule),
        music: settings.is_on(&MusicModule),
    }
}
