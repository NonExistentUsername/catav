//! The CPU probe (`--probe <preset>`): `make energy`'s presets on the Windows and Linux cat
//! (`Catav/Debug/EnergyProbe.swift`, `EnergyMeter.swift`). The cat runs in its corner as usual,
//! at the Large size, with the preset's settings (nothing is read or written); after a 10 s
//! warm-up the process's own CPU time is measured over 30 s (or `--seconds`) and printed as
//! `ENERGY <preset> catav X%` (% of one core), then the app quits.
//!
//! - `idle`, `asleep` (falls asleep after 3 s) and `idle-christmas` (Christmas forced on with
//!   "Always"), each on December 28 at noon, as the Mac's;
//! - `typing`: demo typing at a steady 8 keys/s for the whole run. Pop-ups stay off, the
//!   desktop's default (the Mac's probe types with them on).
//!
//! `--screenshot <path>` saves the window's pixels as the OS holds them, read back after the
//! measurement, as a PNG.

use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::modules::christmas::christmas_module::ChristmasModule;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use std::path::PathBuf;

/// From the cat's start to the measurement's.
pub const WARM_UP: f64 = 10.0;
/// The measurement, unless `--seconds` says otherwise.
pub const MEASURE: f64 = 30.0;
/// `typing`'s text: only characters with a demo key, so every one is a key press. At 8 keys/s
/// one pass (396 keys) outlasts the warm-up and the measurement.
pub const TYPING_TEXT: &str = "the quick brown fox jumps over the lazy dog ";
pub const TYPING_PASSES: usize = 9;
/// `typing`'s pace: a key every 1/8 s.
pub const TYPING_INTERVAL: f64 = 1.0 / 8.0;

/// A preset of `make energy`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Preset {
    Idle,
    Asleep,
    IdleChristmas,
    Typing,
}

impl Preset {
    pub const ALL: [Preset; 4] = [
        Preset::Idle,
        Preset::Asleep,
        Preset::IdleChristmas,
        Preset::Typing,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Preset::Idle => "idle",
            Preset::Asleep => "asleep",
            Preset::IdleChristmas => "idle-christmas",
            Preset::Typing => "typing",
        }
    }

    pub fn parse(name: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.name() == name)
    }

    /// The preset's settings over `config` (`EnergyProbe.run`): Christmas "Always" and on only
    /// for `idle-christmas`, New Year off, falling asleep after 3 s for `asleep`.
    pub fn configure(self, config: &mut BrainConfig) {
        config.modules.set(ChristmasModule::WHEN, 2.0);
        config
            .modules
            .set_on(ModuleID::CHRISTMAS, self == Preset::IdleChristmas);
        if self == Preset::Asleep {
            config.set_sleep_delay(3.0);
        }
        config.modules.set_on(ModuleID::NEW_YEAR, false);
        config.modules.set(NewYearModule::WHEN, 2.0);
        config.modules.set(NewYearModule::LIGHT_MODE, 5.0);
    }

    /// The text demo typing types, for `typing`.
    pub fn typing_text(self) -> Option<String> {
        (self == Preset::Typing).then(|| TYPING_TEXT.repeat(TYPING_PASSES))
    }
}

/// The day the probe's cat lives on: December 28 at noon, northern hemisphere (the Mac's).
pub fn probe_day() -> LocalTime {
    LocalTime::new(12, 28, 43200.0, false)
}

/// What the command line asks for.
#[derive(Clone, PartialEq, Debug)]
pub enum Command {
    /// The cat in its corner.
    Run,
    /// The CPU probe.
    Probe(ProbeArgs),
    /// The usage text.
    Help,
}

#[derive(Clone, PartialEq, Debug)]
pub struct ProbeArgs {
    pub preset: Preset,
    /// The measurement's length.
    pub seconds: f64,
    pub screenshot: Option<PathBuf>,
}

pub const USAGE: &str = "usage: catav-desktop [--probe <idle|asleep|idle-christmas|typing> \
                         [--seconds N] [--screenshot <file.png>]]";

/// The command in `args` (without the program's name).
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut preset = None;
    let mut seconds = MEASURE;
    let mut screenshot = None;
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or(format!("{name} needs a value"));
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--probe" => {
                let name = value("--probe")?;
                preset = Some(Preset::parse(&name).ok_or(format!("no preset {name:?}"))?);
            }
            "--seconds" => {
                let text = value("--seconds")?;
                seconds = text
                    .parse::<f64>()
                    .ok()
                    .filter(|s| s.is_finite() && *s > 0.0 && *s <= 3600.0)
                    .ok_or(format!("--seconds takes 0–3600 s, not {text:?}"))?;
            }
            "--screenshot" => screenshot = Some(PathBuf::from(value("--screenshot")?)),
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    match preset {
        Some(preset) => Ok(Command::Probe(ProbeArgs {
            preset,
            seconds,
            screenshot,
        })),
        None if screenshot.is_some() || seconds != MEASURE => {
            Err("--seconds and --screenshot go with --probe".to_string())
        }
        None => Ok(Command::Run),
    }
}

/// The probe's line: `cpu` seconds of the process's CPU time over `wall` seconds, as % of one
/// core (`EnergyMeter`'s `ENERGY <preset> catav X%`).
pub fn energy_line(preset: Preset, cpu: f64, wall: f64) -> String {
    format!("ENERGY {} catav {:.2}%", preset.name(), cpu / wall * 100.0)
}

/// The process's CPU time so far (user and system), in seconds; `None` where it can't be read.
pub fn cpu_time() -> Option<f64> {
    os_cpu_time()
}

#[cfg(target_os = "linux")]
fn os_cpu_time() -> Option<f64> {
    // SAFETY: getrusage writes the struct it is given and reads nothing else.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    if unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut usage) } != 0 {
        return None;
    }
    let seconds = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    Some(seconds(usage.ru_utime) + seconds(usage.ru_stime))
}

#[cfg(windows)]
fn os_cpu_time() -> Option<f64> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let (mut created, mut exited, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: GetProcessTimes fills the four FILETIMEs; the pseudo-handle needs no closing.
    unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    }
    .ok()?;
    // 100 ns units.
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    Some((ticks(kernel) + ticks(user)) as f64 / 1e7)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn os_cpu_time() -> Option<f64> {
    None
}
