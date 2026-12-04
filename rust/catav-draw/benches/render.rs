//! The renderer's cost per frame: building the display list (`Renderer::apply`) and rasterizing
//! it (`raster::render`) into a reused 2× buffer, timed apart from the cat's own stepping. The
//! counterpart of `CatKitTests/RendererBenchmark.swift`. Also the Mac's path instead of the
//! raster: diffing the list into a layer op stream (`layer_ops::LayerDiff::ops`).
//!
//! Scenes, each 600 frames at the app's Large size (240 pt, scale 2: 480 × 412 px):
//! - **idle:** the default cat from the clock's start, at 30 fps;
//! - **typing:** a key every 0.125 s (8 keys/s, each held 0.07 s), at 60 fps, pop-ups on;
//! - **asleep:** 150 s skipped (the cat falls asleep at 120 s), then 30 fps;
//! - **christmas:** Christmas always on: the hat, falling and settled snow, at 30 fps;
//! - **newYear:** New Year always on, Dec 31 from 23:59:58 (the countdown's last seconds, the
//!   finale, confetti), the garland chasing, fading slowly or in waves: Swift's busiest.
//!
//! idle and typing also at Small (140 pt). Each in the live app's configuration
//! (`RenderOptions { on_screen: true, text: true }`, the Mac's fonts) and as `render(in:)` draws
//! it (`on_screen: false`, the parity reference).
//!
//! Every line prints the mean µs per frame (build + raster), the CPU share of one core that
//! implies at 30 and 60 fps, and a hash of every frame's pixels: equal hashes, equal pictures.
//! A `diff` line under it prints the diff's mean µs, ops and bytes per frame after the first
//! (which creates every layer), and the first frame's ops.
//!
//! A `mac` line per scene times the Mac app's whole per-frame core work, with its options
//! (`{ on_screen, text, core_animation }` all true) and no raster: the session's step, `apply`
//! with the display list's build, and the layer diff, each a mean over the frames after the
//! first, and the allocations per frame. The app's main thread runs mostly on efficiency cores,
//! where these cost 3–5× more.
//!
//! A `desktop` line per scene and scale times what the Windows and Linux app does per frame at
//! the Large size (240 pt) at 100 % and 125 %, with the desktop's options (`{ on_screen, text }`,
//! no Core Animation) and the bundled fonts: frames stepped at the desktop's rates (idle 20,
//! typing 30, asleep 10 fps, `catav_shell::pacer`), each frame's damage against the last
//! (`DamageTracker`) and only that redrawn (`render_region`) into the window's buffer, a frame
//! that didn't change skipped. It prints the µs per presented frame (damage + raster), the share
//! of frames skipped, the damaged share of the window, the step and build per frame, and the
//! share of one core at the rates the frames ran at, beside the same frames each drawn whole
//! (`full`). The two runs' hashes are of every frame's pictures: equal hashes, equal pictures.
//! Typing has the pop-ups off, as the desktop has them by default.
//!
//! Runs only with `CATAV_BENCH=1`, in release: `make draw-bench`. `CATAV_BENCH_FRAMES` (600)
//! and `CATAV_BENCH_RUNS` (3, the best is kept) change the work; `CATAV_BENCH_ONLY` picks scenes
//! by name prefix (`idle,typing`); `CATAV_BENCH_MAC=1` prints the `mac` lines only,
//! `CATAV_BENCH_DESKTOP=1` the `desktop` lines only; `CATAV_BENCH_SCALES` (`1,1.25`) sets the
//! desktop lines' scales.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::strategies::FrameRatePreference;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::geom::Rect;
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::math;
use catav_core::modules::christmas::christmas_module::ChristmasModule;
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_core::session::CatSession;
use catav_draw::fonts::BundledFonts;
#[cfg(target_os = "macos")]
use catav_draw::fonts::MacFonts;
use catav_draw::layer_ops::{self, LayerDiff};
use catav_draw::raster::{self, Cache, Damage, DamageTracker};
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::CatTheme;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tiny_skia::{Color, Pixmap, Transform};

/// The system allocator, counting allocations (the `mac` line's allocs per frame: on the app's
/// efficiency cores memory traffic costs more than the bench's timings show).
struct Counting;

static ALLOCATIONS: AtomicU64 = AtomicU64::new(0);

// SAFETY: forwards to the system allocator unchanged.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller's contract.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract.
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATIONS.fetch_add(1, Ordering::Relaxed);
        // SAFETY: the caller's contract.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn allocations() -> u64 {
    ALLOCATIONS.load(Ordering::Relaxed)
}

fn enabled() -> bool {
    std::env::var("CATAV_BENCH").as_deref() == Ok("1")
}

fn env_or(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

const APP: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: false,
};
const PARITY: RenderOptions = RenderOptions {
    on_screen: false,
    text: true,
    core_animation: false,
};
/// The Mac app's (`catav-ffi`'s `LIVE`).
const MAC: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: true,
};

/// A scene: how the session is set up and what happens before each frame.
struct Scene {
    name: &'static str,
    size: f64,
    fps: f64,
    config: BrainConfig,
    /// Seconds skipped (stepped at 10 fps, the last step drawn) before the timed frames.
    skip: f64,
    /// Key events by time, applied before the frame they precede.
    keys: Vec<(f64, KeyEvent)>,
    /// What the brain hears at the clock's start.
    at_start: Option<LocalTime>,
}

impl Scene {
    fn new(name: &'static str, size: f64) -> Scene {
        Scene {
            name,
            size,
            fps: 30.0,
            config: BrainConfig::new(),
            skip: 0.0,
            keys: vec![],
            at_start: None,
        }
    }
}

/// 8 keys a second, each held 0.07 s, cycling through a sentence (keys without a code wait).
fn typing_keys(seconds: f64) -> Vec<(f64, KeyEvent)> {
    let text: Vec<char> = "the quick brown fox jumps over the lazy dog "
        .chars()
        .collect();
    let mut out = vec![];
    let mut i = 0;
    let mut t = 0.5;
    while t < seconds {
        let ch = text[i % text.len()];
        if let Some(code) = DemoKeys::code(ch) {
            let key = |kind| KeyEvent {
                characters: ch.to_string(),
                ..KeyEvent::new(kind, code, 0.0)
            };
            out.push((t, key(KeyEventKind::Down)));
            out.push((t + 0.07, key(KeyEventKind::Up)));
        }
        i += 1;
        t += 0.125;
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}

fn scenes(frames: usize) -> Vec<Scene> {
    let mut out = vec![];
    for size in [240.0, 140.0] {
        out.push(Scene::new("idle", size));
        out.push(Scene {
            fps: 60.0,
            keys: typing_keys(frames as f64 / 60.0),
            ..Scene::new("typing", size)
        });
    }
    out.push(Scene {
        skip: 150.0,
        ..Scene::new("asleep", 240.0)
    });
    let mut christmas = BrainConfig::new();
    christmas.modules.set(ChristmasModule::WHEN, 2.0);
    christmas.modules.set_on(ModuleID::CHRISTMAS, true);
    out.push(Scene {
        config: christmas,
        ..Scene::new("christmas", 240.0)
    });
    for (name, mode) in [
        ("newYear-chase", 4.0),
        ("newYear-slowFade", 3.0),
        ("newYear-waves", 5.0),
    ] {
        let mut c = BrainConfig::new();
        c.set_sleep_delay(900.0);
        c.modules.set(NewYearModule::WHEN, 2.0);
        c.modules.set(NewYearModule::LIGHT_MODE, mode);
        c.modules.set_on(ModuleID::NEW_YEAR, true);
        out.push(Scene {
            config: c,
            at_start: Some(LocalTime::new(12, 31, 86400.0 - 2.0, false)),
            ..Scene::new(name, 240.0)
        });
    }
    out
}

/// A `size`-point view at scale 2, as catsnap and the Large panel are: its pixels and the canvas
/// transform (bottom-aligned, `frac(2H)` rows cut at the top).
fn geometry(size: f64) -> (Rect, u32, u32, Transform) {
    let bounds = Rect::new(0.0, 0.0, size, size * 172.0 / 200.0);
    let (w, h) = (bounds.width() * 2.0, bounds.height() * 2.0);
    let s = (2.0 * size / 200.0) as f32;
    let base = Transform::from_row(s, 0.0, 0.0, s, 0.0, -(h - h.floor()) as f32);
    (bounds, w as u32, h as u32, base)
}

/// What a run measured.
#[derive(Default, Clone, Copy)]
struct Timing {
    build: Duration,
    raster: Duration,
    /// The layer diff over the frames after the first, its ops (`EndFrame` not counted) and
    /// bytes; and the first frame's ops.
    diff: Duration,
    ops: usize,
    bytes: usize,
    first_ops: usize,
    hash: u64,
    /// What the cat was doing at the first and the last frame (the menu bar's words).
    status: (&'static str, &'static str),
}

impl Timing {
    fn total(&self) -> Duration {
        self.build + self.raster
    }
}

/// FNV-1a over the pixels, eight bytes at a time.
fn hash_into(h: &mut u64, data: &[u8]) {
    for chunk in data.chunks(8) {
        let mut word = [0u8; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        *h ^= u64::from_le_bytes(word);
        *h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
}

fn run(
    scene: &Scene,
    opts: RenderOptions,
    frames: usize,
    fonts: &Arc<dyn catav_draw::raster::Fonts + Send + Sync>,
    catalog: &Arc<BehaviorCatalog>,
) -> Timing {
    let geometry_kb = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let mut session = CatSession::new(
        geometry_kb.clone(),
        scene.config.clone(),
        None,
        catalog.clone(),
    );
    if let Some(lt) = &scene.at_start {
        session.receive(lt);
    }
    let mut renderer = Renderer::new(CatTheme::INK, geometry_kb, catalog);
    renderer.set_fonts(fonts.clone());
    let (bounds, w, h, base) = geometry(scene.size);
    renderer.layout(bounds, 2.0);
    let mut target = Pixmap::new(w, h).expect("a sized view");
    let mut cache = Cache::new();
    let mut diff = LayerDiff::new();
    let mut stream = vec![];
    let mut timing = Timing {
        hash: 0xcbf2_9ce4_8422_2325,
        ..Timing::default()
    };
    let mut start = 0.0;
    if scene.skip > 0.0 {
        if let Some(frame) = session.skip(scene.skip) {
            renderer.apply(&frame, &session, opts);
        }
        start = session.now();
    }
    let mut next_key = 0;
    for i in 1..=frames {
        let t = start + i as f64 / scene.fps;
        while let Some((at, e)) = scene.keys.get(next_key)
            && *at <= t
        {
            session.handle(e.clone());
            next_key += 1;
        }
        let frame = session.step_to(t);
        if i == 1 {
            timing.status.0 = session.status_text();
        }
        let t0 = Instant::now();
        renderer.apply(&frame, &session, opts);
        let list = renderer.display_list();
        let t1 = Instant::now();
        target.fill(Color::TRANSPARENT);
        raster::render(list, &mut target, base, &**fonts, &mut cache);
        let t2 = Instant::now();
        diff.ops(list, &mut stream);
        let t3 = Instant::now();
        timing.build += t1 - t0;
        timing.raster += t2 - t1;
        hash_into(&mut timing.hash, target.data());
        let ops = layer_ops::decode(&stream).expect("a well-formed stream");
        let ops = ops.len().saturating_sub(1);
        if i == 1 {
            timing.first_ops = ops;
        } else {
            timing.diff += t3 - t2;
            timing.ops += ops;
            timing.bytes += stream.len();
        }
    }
    timing.status.1 = session.status_text();
    timing
}

/// What a run of the Mac's path measured, over the frames after the first.
#[derive(Default, Clone, Copy)]
struct MacTiming {
    step: Duration,
    build: Duration,
    diff: Duration,
    /// Allocations and reallocations in the step, the apply and the diff.
    allocations: [u64; 3],
}

impl MacTiming {
    fn total(&self) -> Duration {
        self.step + self.build + self.diff
    }
}

/// The Mac's frame: `catav_step` (the session's step, then `Renderer::apply`) and
/// `catav_layer_ops` (the display list, then the diff), as `catav-ffi` runs them.
fn run_mac(
    scene: &Scene,
    frames: usize,
    fonts: &Arc<dyn catav_draw::raster::Fonts + Send + Sync>,
    catalog: &Arc<BehaviorCatalog>,
) -> MacTiming {
    let geometry_kb = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let mut session = CatSession::new(
        geometry_kb.clone(),
        scene.config.clone(),
        None,
        catalog.clone(),
    );
    if let Some(lt) = &scene.at_start {
        session.receive(lt);
    }
    let mut renderer = Renderer::new(CatTheme::INK, geometry_kb, catalog);
    renderer.set_fonts(fonts.clone());
    let (bounds, ..) = geometry(scene.size);
    renderer.layout(bounds, 2.0);
    let mut diff = LayerDiff::new();
    let mut stream = vec![];
    let mut timing = MacTiming::default();
    let mut start = 0.0;
    if scene.skip > 0.0 {
        if let Some(frame) = session.skip(scene.skip) {
            renderer.apply(&frame, &session, MAC);
        }
        start = session.now();
    }
    let mut next_key = 0;
    for i in 1..=frames {
        let t = start + i as f64 / scene.fps;
        while let Some((at, e)) = scene.keys.get(next_key)
            && *at <= t
        {
            session.handle(e.clone());
            next_key += 1;
        }
        let a0 = allocations();
        let t0 = Instant::now();
        let frame = session.step_to(t);
        let t1 = Instant::now();
        let a1 = allocations();
        renderer.apply(&frame, &session, MAC);
        let list = renderer.display_list();
        let t2 = Instant::now();
        let a2 = allocations();
        diff.ops(list, &mut stream);
        let t3 = Instant::now();
        let a3 = allocations();
        if i > 1 {
            timing.step += t1 - t0;
            timing.build += t2 - t1;
            timing.diff += t3 - t2;
            for (n, d) in timing
                .allocations
                .iter_mut()
                .zip([a1 - a0, a2 - a1, a3 - a2])
            {
                *n += d;
            }
        }
    }
    timing
}

/// The desktop's frame rate for a mode's preference (`catav_shell::pacer::FramePacer::target_fps`
/// with `Policy::Desktop`): asleep 10, typing 30, any other 20 fps, held to the preference's range.
fn desktop_fps(pref: &FrameRatePreference) -> f64 {
    let rate: f64 = if *pref == FrameRatePreference::SLEEPING {
        10.0
    } else if *pref == FrameRatePreference::ACTIVE {
        30.0
    } else {
        20.0
    };
    math::min(math::max(rate, pref.minimum as f64), pref.maximum as f64)
}

/// The desktop line's scenes: the bench's idle, asleep, christmas and newYear-waves, and typing
/// with the pop-ups off (the desktop's default), keys for every frame.
fn desktop_scenes(frames: usize) -> Vec<Scene> {
    let keep = ["idle", "asleep", "christmas", "newYear-waves"];
    let mut out: Vec<Scene> = scenes(frames)
        .into_iter()
        .filter(|s| s.size == 240.0 && keep.contains(&s.name))
        .collect();
    out.insert(
        1,
        Scene {
            keys: typing_keys(frames as f64 / 30.0 + 1.0),
            ..Scene::new("typing", 240.0)
        },
    );
    out
}

/// A `pt`-point view at `scale`, as the desktop sizes its window (`catav_shell::driver::Viewport`):
/// its bounds, pixels and canvas transform.
fn desktop_geometry(pt: f64, scale: f64) -> (Rect, u32, u32, Transform) {
    let bounds = Rect::new(0.0, 0.0, pt, pt * 172.0 / 200.0);
    let (w, h) = (bounds.width() * scale, bounds.height() * scale);
    let s = (scale * pt / 200.0) as f32;
    let base = Transform::from_row(s, 0.0, 0.0, s, 0.0, -(h - h.floor()) as f32);
    (bounds, w.floor() as u32, h.floor() as u32, base)
}

/// What a desktop run measured, over the frames after the first (which draws everything and
/// fills the cache).
#[derive(Default, Clone, Copy)]
struct DesktopTiming {
    step: Duration,
    build: Duration,
    damage: Duration,
    raster: Duration,
    frames: usize,
    presented: usize,
    /// The damaged share of the window, summed over the presented frames.
    share: f64,
    /// The cat's seconds those frames took at the desktop's rates.
    seconds: f64,
    hash: u64,
}

impl DesktopTiming {
    fn total(&self) -> Duration {
        self.step + self.build + self.damage + self.raster
    }

    /// The share of one core, %.
    fn cpu(&self) -> f64 {
        100.0 * self.total().as_secs_f64() / self.seconds
    }
}

/// `frames` desktop frames of `scene` at `scale`: through the damage (`region`), or each drawn
/// whole into a cleared buffer.
fn run_desktop(
    scene: &Scene,
    scale: f64,
    frames: usize,
    region: bool,
    fonts: &Arc<dyn catav_draw::raster::Fonts + Send + Sync>,
    catalog: &Arc<BehaviorCatalog>,
) -> DesktopTiming {
    let geometry_kb = KeyboardGeometry::make(PhysicalLayout::Ansi);
    let mut session = CatSession::new(
        geometry_kb.clone(),
        scene.config.clone(),
        None,
        catalog.clone(),
    );
    session.show_popups = false;
    if let Some(lt) = &scene.at_start {
        session.receive(lt);
    }
    let mut renderer = Renderer::new(CatTheme::INK, geometry_kb, catalog);
    renderer.set_fonts(fonts.clone());
    let (bounds, w, h, base) = desktop_geometry(240.0, scale);
    renderer.layout(bounds, scale);
    let mut target = Pixmap::new(w, h).expect("a sized view");
    let mut cache = Cache::new();
    let mut tracker = DamageTracker::new();
    let mut timing = DesktopTiming {
        hash: 0xcbf2_9ce4_8422_2325,
        ..DesktopTiming::default()
    };
    let mut t = 0.0;
    if scene.skip > 0.0 {
        if let Some(frame) = session.skip(scene.skip) {
            renderer.apply(&frame, &session, APP);
        }
        t = session.now();
    }
    let mut next_key = 0;
    for i in 1..=frames {
        let dt = 1.0 / desktop_fps(&session.frame_rate());
        t += dt;
        while let Some((at, e)) = scene.keys.get(next_key)
            && *at <= t
        {
            session.handle(e.clone());
            next_key += 1;
        }
        let t0 = Instant::now();
        let frame = session.step_to(t);
        let t1 = Instant::now();
        renderer.apply(&frame, &session, APP);
        let list = renderer.display_list();
        let t2 = Instant::now();
        let damage = if region {
            tracker.next(list, (w, h), base, &**fonts)
        } else {
            Damage::Full
        };
        let t3 = Instant::now();
        raster::render_region(list, &mut target, base, &**fonts, &mut cache, &damage);
        let t4 = Instant::now();
        hash_into(&mut timing.hash, target.data());
        if i == 1 {
            continue;
        }
        timing.frames += 1;
        timing.seconds += dt;
        timing.step += t1 - t0;
        timing.build += t2 - t1;
        timing.damage += t3 - t2;
        timing.raster += t4 - t3;
        match &damage {
            Damage::Empty => {}
            Damage::Full => {
                timing.presented += 1;
                timing.share += 1.0;
            }
            Damage::Rects(rects) => {
                timing.presented += 1;
                let area: i64 = rects.iter().map(|r| r.area()).sum();
                timing.share += area as f64 / (w as f64 * h as f64);
            }
        }
    }
    timing
}

/// The desktop lines for `scene`, one per scale.
fn desktop_lines(
    scene: &Scene,
    scales: &[f64],
    frames: usize,
    runs: usize,
    fonts: &Arc<dyn catav_draw::raster::Fonts + Send + Sync>,
    catalog: &Arc<BehaviorCatalog>,
) {
    for &scale in scales {
        let best = |region: bool| {
            let mut best: Option<DesktopTiming> = None;
            for _ in 0..runs {
                let t = run_desktop(scene, scale, frames, region, fonts, catalog);
                if let Some(b) = best {
                    assert_eq!(b.hash, t.hash, "{}: runs drew different frames", scene.name);
                }
                if best.is_none_or(|b| t.total() < b.total()) {
                    best = Some(t);
                }
            }
            best.expect("at least one run")
        };
        let (r, f) = (best(true), best(false));
        assert_eq!(
            r.hash, f.hash,
            "{} at {scale}: the damage drew other frames than full renders",
            scene.name
        );
        let us = |d: Duration, n: usize| d.as_secs_f64() * 1e6 / n.max(1) as f64;
        let n = r.presented;
        println!(
            "BENCH desktop {:<13} {:>4} {:>4.1} fps  {:>7.1} µs/presented (damage {:>5.1} + raster              {:>7.1})  skipped {:>5.1} %  damaged {:>5.1} %  step {:>5.1} + build {:>5.1} µs/frame               CPU {:>5.2} %  (full: raster {:>7.1} µs/frame, CPU {:>5.2} %)  hash {:016x}",
            scene.name,
            scale,
            r.frames as f64 / r.seconds,
            us(r.damage + r.raster, n),
            us(r.damage, n),
            us(r.raster, n),
            100.0 * (r.frames - n) as f64 / r.frames.max(1) as f64,
            100.0 * r.share / n.max(1) as f64,
            us(r.step, r.frames),
            us(r.build, r.frames),
            r.cpu(),
            us(f.raster, f.frames),
            f.cpu(),
            r.hash
        );
    }
}

/// Stand-in for the Mac's fonts where there are none (Linux, Windows): each character a 0.6 em
/// advance, no glyph ink. Off the Mac the bench times the same frames without glyph rasterising.
#[cfg(not(target_os = "macos"))]
struct StubFonts;

#[cfg(not(target_os = "macos"))]
impl catav_draw::raster::Fonts for StubFonts {
    fn glyph_paths(&self, _run: &catav_draw::display_list::TextRun) -> Vec<tiny_skia::Path> {
        Vec::new()
    }

    fn line_width(&self, run: &catav_draw::display_list::TextRun) -> f32 {
        run.text.chars().count() as f32 * 0.6 * run.size
    }
}

fn test_fonts() -> Arc<dyn catav_draw::raster::Fonts + Send + Sync> {
    #[cfg(target_os = "macos")]
    return Arc::new(MacFonts::load().expect("the Mac's system fonts"));
    #[cfg(not(target_os = "macos"))]
    return Arc::new(StubFonts);
}

#[test]
fn render_cost() {
    if !enabled() {
        return;
    }
    let frames = env_or("CATAV_BENCH_FRAMES", 600);
    let runs = env_or("CATAV_BENCH_RUNS", 3).max(1);
    let only: Vec<String> = std::env::var("CATAV_BENCH_ONLY")
        .map(|v| v.split(',').map(str::to_string).collect())
        .unwrap_or_default();
    let mac_only = std::env::var("CATAV_BENCH_MAC").as_deref() == Ok("1");
    let desktop_only = std::env::var("CATAV_BENCH_DESKTOP").as_deref() == Ok("1");
    let fonts = test_fonts();
    let catalog = BehaviorCatalog::standard();
    let picked = |name: &str| only.is_empty() || only.iter().any(|o| name.starts_with(o.as_str()));
    println!("BENCH {frames} frames, best of {runs} runs; µs/frame = build + raster");
    if !mac_only {
        let scales: Vec<f64> = std::env::var("CATAV_BENCH_SCALES")
            .ok()
            .map(|v| v.split(',').filter_map(|s| s.trim().parse().ok()).collect())
            .unwrap_or_else(|| vec![1.0, 1.25]);
        let bundled: Arc<dyn catav_draw::raster::Fonts + Send + Sync> =
            Arc::new(BundledFonts::load());
        for scene in desktop_scenes(frames) {
            if picked(scene.name) {
                desktop_lines(&scene, &scales, frames, runs, &bundled, &catalog);
            }
        }
    }
    if desktop_only {
        return;
    }
    for scene in scenes(frames) {
        if !picked(scene.name) {
            continue;
        }
        let raster_lines: &[(&str, RenderOptions)] = if mac_only {
            &[]
        } else {
            &[("app", APP), ("parity", PARITY)]
        };
        for &(label, opts) in raster_lines {
            let mut best: Option<Timing> = None;
            for _ in 0..runs {
                let t = run(&scene, opts, frames, &fonts, &catalog);
                if let Some(b) = best {
                    assert_eq!(b.hash, t.hash, "{}: runs drew different frames", scene.name);
                }
                if best.is_none_or(|b| t.total() < b.total()) {
                    best = Some(t);
                }
            }
            let b = best.expect("at least one run");
            let per = |d: Duration| d.as_secs_f64() * 1e6 / frames as f64;
            let total = per(b.total());
            let after_first = frames.saturating_sub(1).max(1) as f64;
            println!(
                "BENCH {:<17} {:>3} {:<6} {:>9.1} µs/frame (build {:>7.1} + raster {:>9.1})  \
                 CPU {:>5.1} % at 30 fps, {:>5.1} % at 60 fps  hash {:016x}  ({} → {})",
                scene.name,
                scene.size,
                label,
                total,
                per(b.build),
                per(b.raster),
                total * 30.0 / 1e4,
                total * 60.0 / 1e4,
                b.hash,
                b.status.0,
                b.status.1
            );
            println!(
                "BENCH {:<17} {:>3} {:<6}   diff {:>6.1} µs/frame  {:>6.1} ops/frame  \
                 {:>7.0} bytes/frame  (first frame {} ops)",
                scene.name,
                scene.size,
                label,
                b.diff.as_secs_f64() * 1e6 / after_first,
                b.ops as f64 / after_first,
                b.bytes as f64 / after_first,
                b.first_ops
            );
        }
        let mut best: Option<MacTiming> = None;
        for _ in 0..runs {
            let t = run_mac(&scene, frames, &fonts, &catalog);
            if best.is_none_or(|b| t.total() < b.total()) {
                best = Some(t);
            }
        }
        let b = best.expect("at least one run");
        let per = |d: Duration| d.as_secs_f64() * 1e6 / frames.saturating_sub(1).max(1) as f64;
        let after_first = frames.saturating_sub(1).max(1) as f64;
        println!(
            "BENCH {:<17} {:>3} mac    {:>9.1} µs/frame (step {:>6.1} + apply {:>6.1} + diff \
             {:>6.1})  allocs/frame {:>5.0} + {:>5.0} + {:>5.0}  CPU {:>5.2} % at {} fps",
            scene.name,
            scene.size,
            per(b.total()),
            per(b.step),
            per(b.build),
            per(b.diff),
            b.allocations[0] as f64 / after_first,
            b.allocations[1] as f64 / after_first,
            b.allocations[2] as f64 / after_first,
            per(b.total()) * scene.fps / 1e4,
            scene.fps
        );
    }
}
