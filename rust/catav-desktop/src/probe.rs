//! The CPU probe (`--probe <preset>`): `make energy`'s presets on the Windows and Linux cat
//! (the Mac's energy probe). The cat runs in its corner as usual,
//! at the Large size, with the preset's settings (nothing is read or written); after a 10 s
//! warm-up the process's own CPU time is measured over 30 s (or `--seconds`) and printed as
//! `ENERGY <preset> catav X%` (% of one core), then the app quits.
//!
//! **The ENERGY line:** `ENERGY <preset> catav X%`, X from the CPU time the OS charges the
//! process (`getrusage`; Windows `GetProcessTimes`). On Windows x86-64 it is followed by
//! `cycles Y%`: the process's CPU cycles (`QueryProcessCycleTime`) over the time-stamp counter's
//! ticks in the same wall time (`_rdtsc`), since `GetProcessTimes` is sampled at the 15.6 ms
//! clock tick and can miss part of a 1 ms frame. So `ENERGY idle catav 2.10% cycles 3.40%`.
//! The line right after it is `PROBE <preset> raster X%`: the time the raster took over the
//! measured wall time, as % of one core (so the rest of the process is the ENERGY figure minus it).
//! The raster share is wall-clock time around `render_region` while ENERGY is process CPU time,
//! so on a busy machine the raster share is an upper bound and the rest (ENERGY minus raster) a
//! lower bound.
//!
//! - `idle`, `asleep` (falls asleep after 3 s) and `idle-christmas` (Christmas forced on with
//!   "Always"), each on December 28 at noon, as the Mac's;
//! - `typing`: demo typing at a steady 8 keys/s for the whole run. Pop-ups stay off, the
//!   desktop's default (the Mac's probe types with them on).
//!
//! `--screenshot <path>` saves the window's pixels as the OS holds them, read back after the
//! measurement, as a PNG.
//!
//! `--open settings` (the smoke run's hook) opens Settings as the cat starts, shows each of its
//! tabs in turn for a second through the warm-up ([`PageTour`]), then closes it as the
//! measurement starts: the measurement is the cat's after a window closed. With `--screenshot
//! a.png` each tab's frame goes to `a-settings-<tab>.png` and the window's last frame to
//! `a-settings.png` before it closes. Its window's id and the process's resident memory before,
//! during and after are printed (`PROBE settings …`). `--open stats` opens the statistics window
//! the same way (beside the cat, as with no tray position), saves its frame to `a-stats.png` and
//! closes it as the measurement starts. `--open welcome` does the same with the first-run window.
//!
//! `--keep-open` keeps it open and untouched (on General) through the measurement instead, and
//! `--preview <feature>` opens it on Behavior with the feature's first ▶ scene playing, kept open:
//! the CPU with Settings open, idle or previewing. The passes and pane frames it painted while
//! measured are printed (`PROBE settings painted …`).

use crate::ui::Surface;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::modules::christmas::christmas_module::ChristmasModule;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_core::modules::sleep::sleep_module::SleepModule;
use catav_shell::app::Desktop;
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

    /// The preset's settings over `modules` (`EnergyProbe.run`): Christmas "Always" and on only
    /// for `idle-christmas`, New Year off, falling asleep after 3 s for `asleep`. The cat is then
    /// made from them as the app's is (`Desktop::driver`).
    pub fn configure(self, modules: &mut ModuleSettings) {
        modules.set(ChristmasModule::WHEN, 2.0);
        modules.set_on(ModuleID::CHRISTMAS, self == Preset::IdleChristmas);
        if self == Preset::Asleep {
            modules.set(SleepModule::FALL_ASLEEP_AFTER, 3.0);
        }
        modules.set_on(ModuleID::NEW_YEAR, false);
        modules.set(NewYearModule::WHEN, 2.0);
        modules.set(NewYearModule::LIGHT_MODE, 5.0);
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
    /// A window open through the warm-up, closed as the measurement starts (unless kept open).
    pub open: Option<Surface>,
    /// The window stays open, untouched, through the measurement.
    pub keep_open: bool,
    /// The feature whose first ▶ scene plays in Settings › Behavior, kept open.
    pub preview: Option<ModuleID>,
}

/// The pages the smoke run's Settings shows in turn through the warm-up ([`PageTour`]).
pub const PAGES: [&str; 5] = ["general", "cat", "behavior", "privacy", "about"];

/// The tour of [`PAGES`]: the first shows as Settings opens; a second later it is saved and the
/// next shown, and so on to the last.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct PageTour {
    saved: usize,
}

impl PageTour {
    pub fn new() -> PageTour {
        PageTour::default()
    }

    /// At the cat's time `t` (seconds since it started): the page to save now and the one to
    /// show next (none after the last), once each.
    pub fn step(&mut self, t: f64) -> Option<(&'static str, Option<&'static str>)> {
        let page = *PAGES.get(self.saved)?;
        if t < (self.saved + 1) as f64 {
            return None;
        }
        self.saved += 1;
        Some((page, PAGES.get(self.saved).copied()))
    }
}

pub const USAGE: &str = "\
usage: catav-desktop [--probe <idle|asleep|idle-christmas|typing> [--seconds N] [--screenshot <file.png>]
                     [--open settings|stats|welcome [--keep-open] | --preview <feature>]]

  (no arguments)   the cat in the bottom-right corner of the screen
  --probe PRESET   measure the app's CPU: 10 s warm-up, then N seconds (default 30); prints
                   ENERGY <preset> catav X% [cycles Y%] and quits
  --seconds N      the measurement's length, 0-3600 s
  --screenshot F   save the cat's window, as the OS holds it, to the PNG file F
  --open settings  Settings open through the warm-up, each tab shown in turn, closed as the
                   measurement starts (--open stats, --open welcome: that window, shown once)
  --keep-open      ... or kept open, untouched, through the measurement
  --preview F      Settings open on Behavior, the feature F's first scene playing (sleep,
                   reactions, ...), through the measurement

On Windows the app has no console window. Run the probe so its output waits for it:
  cmd:         start /wait catav-desktop.exe --probe idle
  PowerShell:  catav-desktop.exe --probe idle | Out-Default
(Plainly, the prompt comes back at once and the lines arrive after it.)";

/// The command in `args` (without the program's name).
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Command, String> {
    let mut args = args.into_iter();
    let mut preset = None;
    let mut seconds = MEASURE;
    let mut screenshot = None;
    let mut open = None;
    let mut keep_open = false;
    let mut preview = None;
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
            "--open" => {
                let name = value("--open")?;
                let surface = [Surface::Settings, Surface::Stats, Surface::Welcome]
                    .into_iter()
                    .find(|s| s.name() == name)
                    .ok_or(format!(
                        "--open takes settings, stats or welcome, not {name:?}"
                    ))?;
                open = Some(surface);
            }
            "--keep-open" => keep_open = true,
            "--preview" => {
                let name = value("--preview")?;
                let desktop = Desktop::new();
                let id = desktop
                    .catalog()
                    .settings_order()
                    .iter()
                    .map(|m| m.id())
                    .find(|id| id.name() == name)
                    .ok_or(format!(
                        "--preview takes a feature in Settings, not {name:?}"
                    ))?;
                preview = Some(id);
                open = Some(Surface::Settings);
                keep_open = true;
            }
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    if keep_open && open.is_none() {
        return Err("--keep-open goes with --open settings".to_string());
    }
    match preset {
        Some(preset) => Ok(Command::Probe(ProbeArgs {
            preset,
            seconds,
            screenshot,
            open,
            keep_open,
            preview,
        })),
        None if screenshot.is_some() || seconds != MEASURE || open.is_some() => {
            Err("--seconds, --screenshot, --open and --preview go with --probe".to_string())
        }
        None => Ok(Command::Run),
    }
}

/// The probe's line: `cpu` seconds of the process's CPU time over `wall` seconds, as % of one
/// core (`EnergyMeter`'s `ENERGY <preset> catav X%`), then the cycles' share of one core where
/// it was measured (`cycles Y%`, Windows: see the module's docs).
pub fn energy_line(preset: Preset, cpu: f64, wall: f64, cycles: Option<f64>) -> String {
    let line = format!("ENERGY {} catav {:.2}%", preset.name(), cpu / wall * 100.0);
    match cycles {
        Some(share) => format!("{line} cycles {:.2}%", share * 100.0),
        None => line,
    }
}

/// The probe's raster line: `raster` seconds of drawing over `wall` seconds, as % of one core.
pub fn raster_line(preset: Preset, raster: f64, wall: f64) -> String {
    format!(
        "PROBE {} raster {:.2}%",
        preset.name(),
        raster / wall * 100.0
    )
}

/// The process's CPU cycles so far and the time-stamp counter now, to tell the cycles' share of
/// one core between two readings: Δcycles ÷ Δticks (`QueryProcessCycleTime` counts at the
/// counter's rate). Windows on x86-64 only; `None` elsewhere.
pub fn cycles() -> Option<CycleReading> {
    os_cycles()
}

/// A reading of [`cycles`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CycleReading {
    pub cycles: u64,
    pub ticks: u64,
}

impl CycleReading {
    /// The share of one core the process's cycles took between `self` and `later`; `None` if
    /// the counter didn't move.
    pub fn share_until(&self, later: &CycleReading) -> Option<f64> {
        let ticks = later.ticks.checked_sub(self.ticks).filter(|t| *t > 0)?;
        let cycles = later.cycles.saturating_sub(self.cycles);
        Some(cycles as f64 / ticks as f64)
    }
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn os_cycles() -> Option<CycleReading> {
    use windows::Win32::System::Threading::GetCurrentProcess;
    use windows::Win32::System::WindowsProgramming::QueryProcessCycleTime;
    let mut cycles = 0u64;
    // SAFETY: QueryProcessCycleTime writes the u64 it is given; the pseudo-handle needs no
    // closing; RDTSC reads the time-stamp counter.
    unsafe {
        QueryProcessCycleTime(GetCurrentProcess(), &mut cycles).ok()?;
        Some(CycleReading {
            cycles,
            ticks: core::arch::x86_64::_rdtsc(),
        })
    }
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
fn os_cycles() -> Option<CycleReading> {
    None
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

/// The process's resident memory in KB and its threads (Linux, `/proc/self`); `None` elsewhere.
pub fn memory() -> Option<(u64, usize)> {
    os_memory()
}

#[cfg(target_os = "linux")]
fn os_memory() -> Option<(u64, usize)> {
    let statm = std::fs::read_to_string("/proc/self/statm").ok()?;
    let pages: u64 = statm.split_whitespace().nth(1)?.parse().ok()?;
    // SAFETY: a plain query.
    let page = u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok()?;
    let threads = std::fs::read_dir("/proc/self/task").ok()?.count();
    Some((pages * page / 1024, threads))
}

#[cfg(not(target_os = "linux"))]
fn os_memory() -> Option<(u64, usize)> {
    None
}
