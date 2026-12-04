//! The event loop and the cat's frames. winit runs the loop (`ControlFlow::WaitUntil` the next
//! frame); each frame, at the desktop pacer's rate (idle 20, typing 30, asleep 10 fps):
//! 1. demo keys due (the probe's typing) go to the cat, and wake the pacer;
//! 2. the pointer is polled (Windows: also the click-through poll) and sent in canvas units;
//! 3. `CatDriver::step` steps the cat and says what changed;
//! 4. only that is redrawn into the frame (`render_region`) and presented.
//!
//! The cat is the desktop's ([`Desktop`]): Ctrl shortcuts, its availability, pop-ups off,
//! Large, a random seed, fonts from the system over the bundled ones. Settings files, keys,
//! the tray and placement memory come in later tasks: until then the defaults stand.

use crate::hit::{canvas_point, hit_region, takes_pointer};
use crate::place::corner_position;
use crate::present::{Presenter, Signal};
use crate::probe::{
    Command, CycleReading, ProbeArgs, TYPING_INTERVAL, WARM_UP, cpu_time, cycles, energy_line,
    probe_day,
};
use catav_core::behavior::senses::stimulus::{DragBegan, DragEnded};
use catav_core::behavior::settings_storage::MemoryStorage;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_draw::fonts::BundledFonts;
use catav_draw::raster::{Cache, Fonts, PixelRect, render_region};
use catav_shell::app::Desktop;
use catav_shell::demo::DemoTyper;
use catav_shell::driver::{CatDriver, FrameOut, Pointer, Viewport};
use catav_shell::pacer::{FramePacer, Policy};
use catav_shell::prefs::AppPrefs;
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents, EventLoop};
use winit::window::WindowId;

#[cfg(windows)]
type OsPresenter = crate::present::windows::Win32Presenter;
#[cfg(target_os = "linux")]
type OsPresenter = crate::present::x11::X11Presenter;

/// Runs the app until the window closes, or the probe is done.
pub fn run(command: Command) -> Result<(), String> {
    let probe = match command {
        Command::Probe(args) => Some(args),
        Command::Run | Command::Help => None,
    };
    let mut builder = EventLoop::builder();
    #[cfg(target_os = "linux")]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        builder.with_x11();
    }
    let event_loop = builder
        .build()
        .map_err(|e| format!("the event loop: {e}"))?;
    // No raw device events: on Linux they would wake the loop at every mouse move; on Windows
    // winit would register the keyboard for Raw Input, which is per process (the last
    // registration wins) and is the key reader's (Task 8).
    event_loop.listen_device_events(DeviceEvents::Never);
    let mut app = App {
        probe,
        cat: None,
        error: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|e| format!("the event loop: {e}"))?;
    app.error.map_or(Ok(()), Err)
}

struct App {
    probe: Option<ProbeArgs>,
    cat: Option<Cat>,
    error: Option<String>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.cat.is_some() {
            return;
        }
        match Cat::new(event_loop, self.probe.clone()) {
            Ok(cat) => self.cat = Some(cat),
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        // Windows' cat window isn't winit's: its messages go to its own window procedure.
        #[cfg(target_os = "linux")]
        if let Some(cat) = &mut self.cat {
            cat.presenter.window_event(&event);
        }
        #[cfg(not(target_os = "linux"))]
        let _ = event;
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(cat) = &mut self.cat else {
            return;
        };
        let now = Instant::now();
        if !cat.take_signals(now) {
            event_loop.exit();
            return;
        }
        let presented = (now >= cat.next_frame).then(|| cat.frame(now));
        let mut wake = cat.next_frame;
        if let Some(probe) = &mut cat.probe {
            probe.count(presented);
            match probe.tick(now, &mut cat.presenter, &mut cat.timing) {
                Some(deadline) => wake = wake.min(deadline),
                None => {
                    event_loop.exit();
                    return;
                }
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
    }
}

/// The cat on screen.
struct Cat {
    driver: CatDriver,
    pacer: FramePacer,
    presenter: OsPresenter,
    /// The frame the window shows: its pixels at the window's size.
    frame: Pixmap,
    cache: Cache,
    /// The cat's width in points (the Large size), and the display's scale.
    width: f64,
    scale: f64,
    viewport: Viewport,
    hit: [PixelRect; 2],
    /// The cat's clock starts with the window.
    start: Instant,
    next_frame: Instant,
    /// The pointer goes to the cat (not in the probe, as on the Mac).
    tracks_pointer: bool,
    grabbable: bool,
    /// Between `Signal::DragBegan` and `DragEnded`.
    dragging: bool,
    /// Where the frames' time goes (the probe reports it).
    timing: Timing,
    demo: Option<DemoTyper>,
    probe: Option<Probe>,
}

impl Cat {
    fn new(event_loop: &ActiveEventLoop, probe: Option<ProbeArgs>) -> Result<Cat, String> {
        let desktop = Desktop::new();
        let prefs = AppPrefs::desktop();
        // The settings file comes with Task 10; until then the defaults (or the probe's preset).
        let mut modules = desktop.load_settings(&MemoryStorage::new());
        if let Some(p) = &probe {
            p.preset.configure(&mut modules);
        }
        let seed = random_seed();
        let (fonts, fonts_name) = load_fonts();
        let mut driver = desktop.driver(&prefs, modules, PhysicalLayout::PcAnsi, seed, Some(fonts));
        if probe.is_some() {
            driver.receive(&probe_day(), 0.0);
        }

        #[cfg(windows)]
        let (work, scale) = OsPresenter::primary_work_area()?;
        #[cfg(target_os = "linux")]
        let (work, scale) = OsPresenter::primary_work_area(event_loop)?;
        let width = prefs.size.width();
        if !driver.set_width(width, scale) {
            return Err(format!("no cat at {width} pt and scale {scale}"));
        }
        let viewport = driver.viewport().ok_or("no pixels for the cat")?;
        let size = (viewport.width, viewport.height);
        let at = corner_position(work, size, scale);
        #[cfg(windows)]
        let mut presenter = {
            let _ = event_loop;
            OsPresenter::new(size, at)?
        };
        #[cfg(target_os = "linux")]
        let mut presenter = OsPresenter::new(event_loop, size, at)?;
        let hit = hit_region(&viewport);
        presenter.set_hit_region(&hit);
        let frame = Pixmap::new(size.0, size.1).ok_or("no pixels for the cat")?;

        let start = Instant::now();
        let demo = probe
            .as_ref()
            .and_then(|p| p.preset.typing_text())
            .map(|text| {
                let mut demo = DemoTyper::new(seed);
                demo.set_key_interval(TYPING_INTERVAL..=TYPING_INTERVAL);
                demo.set_text(Some(&text), 0.0);
                demo
            });
        let probe = probe.map(|args| {
            println!(
                "PROBE {} {}, {}x{} px at {} %, fonts {fonts_name}",
                args.preset.name(),
                presenter.describe(),
                size.0,
                size.1,
                (scale * 100.0).round()
            );
            let _ = std::io::stdout().flush();
            Probe::new(args, start)
        });
        let mut cat = Cat {
            driver,
            pacer: FramePacer::new(Policy::Desktop),
            presenter,
            frame,
            cache: Cache::new(),
            width,
            scale,
            viewport,
            hit,
            start,
            next_frame: start,
            tracks_pointer: probe.is_none(),
            grabbable: false,
            dragging: false,
            timing: Timing::default(),
            demo,
            probe,
        };
        // The window's own display, should it differ from the primary's scale.
        let actual = cat.presenter.scale();
        cat.relayout(actual, start);
        Ok(cat)
    }

    /// The cat's time at `now`.
    fn time(&self, now: Instant) -> f64 {
        now.duration_since(self.start).as_secs_f64()
    }

    /// One frame at `now`, and when the next one is due; whether it was presented.
    fn frame(&mut self, now: Instant) -> bool {
        let t = self.time(now);
        if let Some(demo) = &mut self.demo
            && demo.press_due(t, &mut self.driver) > 0
        {
            self.pacer.on_key();
        }
        let t0 = Instant::now();
        let pointer = self.pointer();
        let t1 = Instant::now();
        let step = self.driver.step(t, pointer);
        self.pacer.on_frame(step.info.frame_rate);
        let presented = matches!(step.out, FrameOut::Damage(_));
        let t2 = Instant::now();
        let mut t3 = t2;
        if let FrameOut::Damage(damage) = &step.out {
            render_region(
                self.driver.display_list(),
                &mut self.frame,
                self.viewport.base,
                self.driver.fonts(),
                &mut self.cache,
                damage,
            );
            t3 = Instant::now();
            self.presenter.present(&self.frame, damage);
        }
        let t4 = Instant::now();
        self.timing.add([t1 - t0, t2 - t1, t3 - t2, t4 - t3]);
        let period = Duration::from_secs_f64(1.0 / f64::from(self.pacer.fps()));
        self.next_frame += period;
        if self.next_frame <= now {
            // Late (the loop was busy, or the machine slept): no burst of frames to catch up.
            self.next_frame = now + period;
        }
        presented
    }

    /// The pointer for the cat, in canvas units; the cat anticipates a grab while Alt is held
    /// over its head or back, or while it is dragged.
    fn pointer(&mut self) -> Pointer {
        let state = self.presenter.pointer();
        let over = state.is_some_and(|p| p.alt && takes_pointer(&self.hit, p.x, p.y));
        let grabbable = over || self.dragging;
        if grabbable != self.grabbable {
            self.grabbable = grabbable;
            self.driver.set_grabbable(grabbable);
        }
        match state {
            _ if !self.tracks_pointer => Pointer::Untracked,
            Some(p) => Pointer::At(canvas_point(&self.viewport, p.x, p.y)),
            None => Pointer::Away,
        }
    }

    /// What happened to the window since the last frame. False when it closed.
    fn take_signals(&mut self, now: Instant) -> bool {
        let t = self.time(now);
        for signal in self.presenter.signals() {
            match signal {
                Signal::DragBegan => {
                    self.dragging = true;
                    self.driver.receive(&DragBegan, t);
                }
                Signal::DragEnded => {
                    self.dragging = false;
                    self.driver.receive(&DragEnded, t);
                }
                Signal::Scale(scale) => self.relayout(scale, now),
                Signal::Exposed => {
                    self.driver.invalidate();
                    self.next_frame = now;
                }
                Signal::Closed => return false,
            }
        }
        true
    }

    /// The window is on a display of another `scale`: the frame, the hit region and the window
    /// take its size, and the next frame, drawn whole, comes now.
    fn relayout(&mut self, scale: f64, now: Instant) {
        if scale == self.scale || !self.driver.set_width(self.width, scale) {
            return;
        }
        let Some(viewport) = self.driver.viewport() else {
            return;
        };
        let Some(frame) = Pixmap::new(viewport.width, viewport.height) else {
            return;
        };
        self.scale = scale;
        self.viewport = viewport;
        self.frame = frame;
        self.driver.invalidate();
        self.hit = hit_region(&viewport);
        self.presenter.set_hit_region(&self.hit);
        self.next_frame = now;
    }
}

/// The system's UI font over the bundled Noto Sans, or the bundled fonts alone; and which.
fn load_fonts() -> (Arc<dyn Fonts + Send + Sync>, &'static str) {
    #[cfg(windows)]
    let system = catav_draw::fonts::WindowsFonts::load();
    #[cfg(target_os = "linux")]
    let system = catav_draw::fonts::LinuxFonts::load();
    match system {
        Some(fonts) => (Arc::new(fonts), "system"),
        None => (Arc::new(BundledFonts::load()), "bundled"),
    }
}

/// A seed of its own for each launch (`CatSession`'s default is a fixed 42; the Mac's
/// `CatView` draws one too): std's randomly keyed hasher, over the time and the process id.
fn random_seed() -> u64 {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    h.write_u128(nanos);
    h.write_u32(std::process::id());
    h.finish()
}

/// The CPU probe's clock: the warm-up, then the measurement of the process's CPU time.
struct Probe {
    args: ProbeArgs,
    measure_from: Instant,
    /// Once measuring: when it began, the CPU time then, and the cycles (Windows x86-64).
    started: Option<(Instant, f64, Option<CycleReading>)>,
    /// While measuring: the loop's wake-ups, the frames stepped and those presented.
    wakes: u64,
    frames: u64,
    presented: u64,
}

impl Probe {
    fn new(args: ProbeArgs, start: Instant) -> Probe {
        Probe {
            args,
            measure_from: start + Duration::from_secs_f64(WARM_UP),
            started: None,
            wakes: 0,
            frames: 0,
            presented: 0,
        }
    }

    /// A wake-up of the loop, with a frame (`Some(presented)`) or without.
    fn count(&mut self, frame: Option<bool>) {
        if self.started.is_none() {
            return;
        }
        self.wakes += 1;
        if let Some(presented) = frame {
            self.frames += 1;
            self.presented += u64::from(presented);
        }
    }

    /// Moves the probe on at `now`: when it next needs waking, or `None` when it is done (the
    /// line printed, the screenshot saved).
    fn tick(
        &mut self,
        now: Instant,
        presenter: &mut OsPresenter,
        timing: &mut Timing,
    ) -> Option<Instant> {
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
        let wall = now.duration_since(from).as_secs_f64();
        let used = cpu_time().unwrap_or(f64::NAN) - cpu;
        let share = cycles_from
            .zip(cycles())
            .and_then(|(a, b)| a.share_until(&b));
        println!("{}", energy_line(self.args.preset, used, wall, share));
        let failures = presenter.failures();
        let last = match &failures.last {
            Some(why) => format!(" (last: {why})"),
            None => String::new(),
        };
        println!(
            "PROBE {} frames {} ({:.1} fps), presented {}, present failures {}{last}, loop wake-ups {}",
            self.args.preset.name(),
            self.frames,
            self.frames as f64 / wall,
            self.presented,
            failures.count,
            self.wakes
        );
        let [pointer, step, draw, present] = timing.per_frame();
        println!(
            "PROBE {} µs a frame: pointer {pointer:.0}, step {step:.0}, draw {draw:.0}, present {present:.0}",
            self.args.preset.name(),
        );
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

/// The frames' time in each part: the pointer poll, the step (with the damage), the raster,
/// the present.
#[derive(Default)]
struct Timing {
    frames: u32,
    parts: [Duration; 4],
}

impl Timing {
    fn add(&mut self, parts: [Duration; 4]) {
        self.frames += 1;
        for (sum, part) in self.parts.iter_mut().zip(parts) {
            *sum += part;
        }
    }

    /// Each part's mean, in µs.
    fn per_frame(&self) -> [f64; 4] {
        let n = f64::from(self.frames.max(1));
        self.parts.map(|d| d.as_secs_f64() * 1e6 / n)
    }
}
