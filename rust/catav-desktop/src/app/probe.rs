//! The CPU probe's clock and its lines (`--probe`): the warm-up, the measurement, the
//! `--open` window's tour and screenshots.

use super::cat::{Keys, OsPresenter};
use super::timing::Timing;
use crate::keys::KeyboardAccess;
use crate::png::Shot;
use crate::present::Presenter;
use crate::probe::{
    CycleReading, PageTour, ProbeArgs, WARM_UP, cpu_time, cycles, energy_line, memory, raster_line,
};
use crate::senses::Reading;
use crate::ui::Surface;
use crate::ui::host::{UiWindow, Windows};
use crate::ui::painter::Counts;
use std::io::Write;
use std::time::{Duration, Instant};

/// The process's resident memory and threads, for the probe's lines.
pub(super) fn memory_line() -> String {
    match memory() {
        Some((kb, threads)) => format!("rss {kb} KB, threads {threads}"),
        None => "rss unknown".to_string(),
    }
}

/// The CPU probe's clock: the warm-up, then the measurement of the process's CPU time.
pub(super) struct Probe {
    pub(super) args: ProbeArgs,
    measure_from: Instant,
    /// Once measuring: when it began, the CPU time then, and the cycles (Windows x86-64).
    started: Option<(Instant, f64, Option<CycleReading>)>,
    /// While measuring: the loop's wake-ups, the frames stepped and those presented.
    wakes: u64,
    frames: u64,
    presented: u64,
    /// The senses' ticks, and where the last idle time came from.
    ticks: u64,
    idle_source: &'static str,
    has_city: bool,
    /// The tray: "up", or none and why.
    pub(super) tray: String,
    /// The lines are printed (winit on Windows may call the loop again after `exit`).
    done: bool,
    /// The cat's start.
    start: Instant,
    /// `--open`'s window: its tour of the pages through the warm-up; the warm-up's end seen
    /// (the window closed, or its paints counted from then); its paints said.
    tour: PageTour,
    window_closed: bool,
    counts_from: Option<Counts>,
    counts_said: bool,
}

impl Probe {
    pub(super) fn new(args: ProbeArgs, start: Instant) -> Probe {
        Probe {
            args,
            measure_from: start + Duration::from_secs_f64(WARM_UP),
            started: None,
            wakes: 0,
            frames: 0,
            presented: 0,
            ticks: 0,
            idle_source: "none yet",
            has_city: false,
            tray: String::new(),
            done: false,
            start,
            tour: PageTour::new(),
            window_closed: false,
            counts_from: None,
            counts_said: false,
        }
    }

    /// `--open`'s window at `now`: through the warm-up, its tour of the pages, each saved beside
    /// the screenshot; at the warm-up's end its last frame saved beside it, then closed (the
    /// measurement that follows is the cat's after a window closed) or, kept open, its paints
    /// counted from then, and said at the measurement's end. The memory said around it.
    pub(super) fn windows(&mut self, now: Instant, windows: &mut Windows) {
        let Some(surface) = self.args.open else {
            return;
        };
        let name = surface.name();
        if now < self.measure_from {
            if self.args.keep_open || surface != Surface::Settings {
                return;
            }
            let t = now.duration_since(self.start).as_secs_f64();
            if let Some((page, next)) = self.tour.step(t)
                && let Some(window) = windows.get_mut(surface)
            {
                if let Some(path) = &self.args.screenshot {
                    let what = format!("{name}-{page}");
                    save_shot(&window.screenshot(), &beside(path, &what), &what);
                }
                if let Some(next) = next {
                    window.show_page(next);
                }
            }
            return;
        }
        if !self.window_closed {
            self.window_closed = true;
            match windows.get(surface) {
                Some(window) => {
                    println!("PROBE {name} open, {}", memory_line());
                    if let Some(path) = &self.args.screenshot {
                        save_shot(&window.screenshot(), &beside(path, name), name);
                    }
                }
                None => println!("PROBE {name} wasn't open"),
            }
            if self.args.keep_open {
                self.counts_from = windows.get(surface).map(UiWindow::counts);
                println!("PROBE {name} kept open, {}", memory_line());
            } else {
                windows.close(surface);
                println!("PROBE {name} closed, {}", memory_line());
            }
            let _ = std::io::stdout().flush();
            return;
        }
        let ended = self
            .started
            .is_some_and(|(from, ..)| now >= from + Duration::from_secs_f64(self.args.seconds));
        if self.args.keep_open && ended && !std::mem::replace(&mut self.counts_said, true) {
            match (self.counts_from, windows.get(surface)) {
                (Some(from), Some(window)) => {
                    let to = window.counts();
                    println!(
                        "PROBE {name} painted {} passes and {} pane frames while measured",
                        to.passes - from.passes,
                        to.pane_frames - from.pane_frames
                    );
                }
                _ => println!("PROBE {name} wasn't open while measured"),
            }
        }
    }

    /// A wake-up of the loop, with a frame (`Some(presented)`) or without.
    pub(super) fn count(&mut self, frame: Option<bool>) {
        if self.started.is_none() {
            return;
        }
        self.wakes += 1;
        if let Some(presented) = frame {
            self.frames += 1;
            self.presented += u64::from(presented);
        }
    }

    /// A tick's readings: read (their cost is the app's), counted, not sent.
    pub(super) fn sensed(&mut self, reading: &Reading) {
        self.ticks += 1;
        self.idle_source = reading.idle_source;
        self.has_city = reading
            .local_time
            .is_some_and(|l| l.zone_latitude.is_some());
    }

    /// Moves the probe on at `now`: when it next needs waking, or `None` when it is done (the
    /// lines printed, the screenshot saved).
    pub(super) fn tick(
        &mut self,
        now: Instant,
        presenter: &mut OsPresenter,
        timing: &mut Timing,
        keys: &Keys,
    ) -> Option<Instant> {
        if self.done {
            return None;
        }
        let Some((from, cpu, cycles_from)) = self.started else {
            if now < self.measure_from {
                return Some(self.measure_from);
            }
            *timing = Timing::default();
            self.started = Some((now, cpu_time().unwrap_or(f64::NAN), cycles()));
            return Some(now + Duration::from_secs_f64(self.args.seconds));
        };
        let end = from + Duration::from_secs_f64(self.args.seconds);
        if now < end {
            return Some(end);
        }
        self.done = true;
        let wall = now.duration_since(from).as_secs_f64();
        let used = cpu_time().unwrap_or(f64::NAN) - cpu;
        let share = cycles_from
            .zip(cycles())
            .and_then(|(a, b)| a.share_until(&b));
        println!("{}", energy_line(self.args.preset, used, wall, share));
        println!(
            "{}",
            raster_line(self.args.preset, timing.raster().as_secs_f64(), wall)
        );
        let failures = presenter.failures();
        let last = match &failures.last {
            Some(why) => format!(" (last: {why})"),
            None => String::new(),
        };
        let name = self.args.preset.name();
        println!(
            "PROBE {name} frames {} ({:.1} fps), presented {}, present failures {}{last}, loop wake-ups {}",
            self.frames,
            self.frames as f64 / wall,
            self.presented,
            failures.count,
            self.wakes
        );
        let [pointer, step, draw, present] = timing.per_frame();
        println!(
            "PROBE {name} µs a frame: pointer {pointer:.0}, step {step:.0}, draw {draw:.0}, present {present:.0}",
        );
        // How many keys, never which.
        let counts = keys.flow.counts().unwrap_or_default();
        println!(
            "PROBE {name} keys: {}, {} key events read, text from {}",
            keys.access
                .map_or("not known yet", KeyboardAccess::describe),
            counts.keys,
            keys.flow.keyboard().translator().source(),
        );
        // How many times a password field took or lost the focus, or the session locked, never
        // where.
        println!(
            "PROBE {name} password fields: {}, {} focus changes, {} lock changes",
            keys.flow
                .route()
                .detection()
                .map_or("not known yet", crate::secure::Detection::describe),
            counts.password_changes,
            counts.lock_changes,
        );
        // Where the senses came from, never what they read.
        println!(
            "PROBE {name} senses: {} ticks, idle from {}, zone city {}",
            self.ticks,
            self.idle_source,
            if self.has_city { "known" } else { "unknown" },
        );
        println!("PROBE {name} tray: {}", self.tray);
        if let Some(surface) = self.args.open {
            println!("PROBE {} after, {}", surface.name(), memory_line());
        }
        if let Some(path) = &self.args.screenshot {
            match presenter.screenshot() {
                Some(shot) => match shot.save(path) {
                    Ok(()) => println!(
                        "SCREENSHOT {} {}x{}, {} visible px",
                        path.display(),
                        shot.width,
                        shot.height,
                        shot.visible_pixels()
                    ),
                    Err(e) => eprintln!("catav-desktop: the screenshot: {e}"),
                },
                None => eprintln!("catav-desktop: no screenshot of the window"),
            }
        }
        let _ = std::io::stdout().flush();
        None
    }
}

/// Saves `shot` to `path`, said on stdout (`SCREENSHOT <path> WxH, <what>`), or why not.
fn save_shot(shot: &Shot, path: &std::path::Path, what: &str) {
    match shot.save(path) {
        Ok(()) => println!(
            "SCREENSHOT {} {}x{}, {what}",
            path.display(),
            shot.width,
            shot.height
        ),
        Err(e) => eprintln!("catav-desktop: the {what} screenshot: {e}"),
    }
}

/// `a.png` → `a-<name>.png`, in the same folder.
fn beside(path: &std::path::Path, name: &str) -> std::path::PathBuf {
    let stem = path
        .file_stem()
        .map_or_else(|| "screenshot".into(), |s| s.to_string_lossy().into_owned());
    path.with_file_name(format!("{stem}-{name}.png"))
}
