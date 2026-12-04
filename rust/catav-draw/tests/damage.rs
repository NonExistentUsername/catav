//! Dirty rects for a live window (`raster::damage`, `raster::render_region`, `DamageTracker`): the
//! desktop keeps the last frame in its buffer and redraws only what changed, and skips a frame
//! whose display list didn't change.
//!
//! The promise held here (Review Focus 4): a frame drawn over the last one through its damage is,
//! pixel for pixel, a fresh full render of it, through every bench scene at the desktop's scales
//! and frame rates; a new scale or size redraws everything. Text is drawn with the bundled Noto
//! Sans subset, so the pixels are the same on every OS.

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
use catav_draw::display_list::DisplayList;
use catav_draw::fonts::{BundledFonts, DesktopFonts};
use catav_draw::raster::{self, Cache, Damage, DamageTracker, damage, render_region};
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::CatTheme;
use std::sync::{Arc, OnceLock};
use tiny_skia::{Pixmap, Transform};

/// The desktop's options: on screen, text, no Core Animation.
const DESKTOP: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: false,
};

/// The Large cat.
const LARGE: f64 = 240.0;

/// Frames per scene.
const FRAMES: usize = 300;

fn fonts() -> Arc<DesktopFonts> {
    static FONTS: OnceLock<Arc<DesktopFonts>> = OnceLock::new();
    FONTS.get_or_init(|| Arc::new(BundledFonts::load())).clone()
}

/// A view `pt` points wide at `scale`: its pixels and the canvas transform (the canvas
/// bottom-aligned, the rows of a fractional height cut at the top), as the desktop shell sizes
/// its window.
fn viewport(pt: f64, scale: f64) -> (Rect, u32, u32, Transform) {
    let bounds = Rect::new(0.0, 0.0, pt, pt * 172.0 / 200.0);
    let (w, h) = (bounds.width() * scale, bounds.height() * scale);
    let s = (scale * pt / 200.0) as f32;
    let base = Transform::from_row(s, 0.0, 0.0, s, 0.0, -(h - h.floor()) as f32);
    (bounds, w.floor() as u32, h.floor() as u32, base)
}

/// The desktop's frame rate for a mode's preference (`catav_shell::pacer`, `Policy::Desktop`):
/// asleep 10, typing 30, idle 20, each held to the preference's range.
fn desktop_fps(pref: FrameRatePreference) -> f64 {
    let rate: f64 = if pref == FrameRatePreference::SLEEPING {
        10.0
    } else if pref == FrameRatePreference::ACTIVE {
        30.0
    } else {
        20.0
    };
    math::min(math::max(rate, pref.minimum as f64), pref.maximum as f64)
}

/// A bench scene (`benches/render.rs`).
struct Scene {
    config: BrainConfig,
    /// Seconds skipped before the first frame.
    skip: f64,
    /// Key events by time.
    keys: Vec<(f64, KeyEvent)>,
    at_start: Option<LocalTime>,
    popups: bool,
}

impl Scene {
    fn new() -> Scene {
        Scene {
            config: BrainConfig::new(),
            skip: 0.0,
            keys: vec![],
            at_start: None,
            popups: true,
        }
    }
}

/// 8 keys a second, each held 0.07 s, cycling through a sentence.
fn typing_keys(seconds: f64) -> Vec<(f64, KeyEvent)> {
    let text: Vec<char> = "the quick brown fox jumps over the lazy dog "
        .chars()
        .collect();
    let mut out = vec![];
    let (mut i, mut t) = (0, 0.5);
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

fn scene(name: &str) -> Scene {
    match name {
        "idle" => Scene::new(),
        "typing" => Scene {
            keys: typing_keys(FRAMES as f64 / 30.0 + 1.0),
            ..Scene::new()
        },
        "typing-quiet" => Scene {
            keys: typing_keys(FRAMES as f64 / 30.0 + 1.0),
            popups: false,
            ..Scene::new()
        },
        "asleep" => Scene {
            skip: 150.0,
            ..Scene::new()
        },
        "christmas" => {
            let mut c = BrainConfig::new();
            c.modules.set(ChristmasModule::WHEN, 2.0);
            c.modules.set_on(ModuleID::CHRISTMAS, true);
            Scene {
                config: c,
                ..Scene::new()
            }
        }
        _ => {
            let mode = match name {
                "newYear-chase" => 4.0,
                "newYear-slowFade" => 3.0,
                _ => 5.0,
            };
            let mut c = BrainConfig::new();
            c.set_sleep_delay(900.0);
            c.modules.set(NewYearModule::WHEN, 2.0);
            c.modules.set(NewYearModule::LIGHT_MODE, mode);
            c.modules.set_on(ModuleID::NEW_YEAR, true);
            Scene {
                config: c,
                at_start: Some(LocalTime::new(12, 31, 86400.0 - 2.0, false)),
                ..Scene::new()
            }
        }
    }
}

/// A scene's cat, stepped at the desktop's rates and drawn with its options.
struct Live {
    session: CatSession,
    renderer: Renderer,
    keys: Vec<(f64, KeyEvent)>,
    next_key: usize,
    t: f64,
}

impl Live {
    fn new(scene: &Scene, bounds: Rect, scale: f64) -> Live {
        let catalog = BehaviorCatalog::standard();
        let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
        let mut session = CatSession::new(
            geometry.clone(),
            scene.config.clone(),
            None,
            catalog.clone(),
        );
        session.show_popups = scene.popups;
        if let Some(lt) = &scene.at_start {
            session.receive(lt);
        }
        let mut renderer = Renderer::new(CatTheme::INK, geometry, &catalog);
        renderer.set_fonts(fonts());
        renderer.layout(bounds, scale);
        if scene.skip > 0.0
            && let Some(frame) = session.skip(scene.skip)
        {
            renderer.apply(&frame, &session, DESKTOP);
        }
        Live {
            t: session.now(),
            session,
            renderer,
            keys: scene.keys.clone(),
            next_key: 0,
        }
    }

    /// The next frame, one desktop frame after the last.
    fn step(&mut self) -> &DisplayList {
        self.t += 1.0 / desktop_fps(self.session.frame_rate());
        while let Some((at, e)) = self.keys.get(self.next_key)
            && *at <= self.t
        {
            self.session.handle(e.clone());
            self.next_key += 1;
        }
        let frame = self.session.step_to(self.t);
        self.renderer.apply(&frame, &self.session, DESKTOP);
        self.renderer.display_list()
    }
}

/// A fresh full render: a clear target, a new cache.
fn fresh(list: &DisplayList, w: u32, h: u32, base: Transform) -> Pixmap {
    let mut p = Pixmap::new(w, h).unwrap();
    raster::render(list, &mut p, base, &*fonts(), &mut Cache::new());
    p
}

/// The first pixel where `a` and `b` differ.
fn first_difference(a: &Pixmap, b: &Pixmap) -> Option<(u32, u32, [u8; 4], [u8; 4])> {
    let w = a.width();
    a.data()
        .chunks_exact(4)
        .zip(b.data().chunks_exact(4))
        .position(|(x, y)| x != y)
        .map(|i| {
            let px = |d: &[u8]| [d[i * 4], d[i * 4 + 1], d[i * 4 + 2], d[i * 4 + 3]];
            (i as u32 % w, i as u32 / w, px(a.data()), px(b.data()))
        })
}

/// What a run's damage was like.
#[derive(Default, Debug)]
struct Tally {
    empty: usize,
    full: usize,
    rects: usize,
    /// The damaged share of the target, summed over the frames with rects.
    share: f64,
}

/// Frames `from..to` of `name` at `scale`: each drawn over the last through its damage equals a
/// fresh full render of it. The frames before `from` are stepped and built but not drawn, so the
/// first one drawn is whole. Every frame is compared with a full render into a clear target
/// through a cache warmed alongside, and every fiftieth with one through a new cache too.
fn region_equals_full(name: &str, scale: f64, from: usize, to: usize) -> Tally {
    let s = scene(name);
    let (bounds, w, h, base) = viewport(LARGE, scale);
    let mut live = Live::new(&s, bounds, scale);
    for _ in 0..from {
        live.step();
    }
    let fonts = fonts();
    let mut tracker = DamageTracker::new();
    let (mut target, mut cache) = (Pixmap::new(w, h).unwrap(), Cache::new());
    let mut warm = Cache::new();
    let mut tally = Tally::default();
    for i in from..to {
        let list = live.step();
        let d = tracker.next(list, (w, h), base, &*fonts);
        match &d {
            Damage::Empty => tally.empty += 1,
            Damage::Full => tally.full += 1,
            Damage::Rects(rects) => {
                tally.rects += 1;
                let area: i64 = rects.iter().map(|r| r.area()).sum();
                tally.share += area as f64 / (w as f64 * h as f64);
            }
        }
        if i == from {
            assert_eq!(
                d,
                Damage::Full,
                "{name} at {scale}: the first frame is drawn whole"
            );
        } else {
            assert_ne!(
                d,
                Damage::Full,
                "{name} at {scale}: frame {i} needn't be whole"
            );
        }
        render_region(list, &mut target, base, &*fonts, &mut cache, &d);
        let mut full = Pixmap::new(w, h).unwrap();
        raster::render(list, &mut full, base, &*fonts, &mut warm);
        if let Some((x, y, got, want)) = first_difference(&target, &full) {
            panic!(
                "{name} at {scale}: frame {i} ({d:?}) differs from a full render at ({x}, {y}): \
                 {got:?}, not {want:?}"
            );
        }
        if (i - from).is_multiple_of(50) {
            assert!(
                full.data() == fresh(list, w, h, base).data(),
                "{name} at {scale}: frame {i}: a warm cache drew another picture than a fresh one"
            );
        }
    }
    println!(
        "{name} at {scale}, frames {from}..{to}: {} empty, {} full, {} with rects (mean share \
         {:.1} %)",
        tally.empty,
        tally.full,
        tally.rects,
        100.0 * tally.share / tally.rects.max(1) as f64
    );
    tally
}

/// One test per part of a scene's frames at a scale, so they run side by side: each part's
/// first frame is drawn whole, every other through its damage.
macro_rules! region_tests {
    ($($test:ident: $scene:literal at $scale:literal, frames $from:literal..$to:literal;)*) => {
        $(
            #[test]
            fn $test() {
                let t = region_equals_full($scene, $scale, $from, $to);
                if $scene == "idle" {
                    // The keyboard and the ground shadows stay: the damage is the cat.
                    assert!(t.share / (t.rects.max(1) as f64) < 0.6, "{t:?}");
                }
            }
        )*
    };
}

// Every bench scene, 300 frames at the desktop's rates, at the common laptop's 125 % or at
// 100 %; idle at both. HiDPI displays (150 %, 200 %) for 100 frames.
region_tests! {
    render_region_equals_full_render_idle_100_a: "idle" at 1.0, frames 0..100;
    render_region_equals_full_render_idle_100_b: "idle" at 1.0, frames 100..200;
    render_region_equals_full_render_idle_100_c: "idle" at 1.0, frames 200..300;
    render_region_equals_full_render_idle_125_a: "idle" at 1.25, frames 0..100;
    render_region_equals_full_render_idle_125_b: "idle" at 1.25, frames 100..200;
    render_region_equals_full_render_idle_125_c: "idle" at 1.25, frames 200..300;
    render_region_equals_full_render_typing_125_a: "typing" at 1.25, frames 0..100;
    render_region_equals_full_render_typing_125_b: "typing" at 1.25, frames 100..200;
    render_region_equals_full_render_typing_125_c: "typing" at 1.25, frames 200..300;
    render_region_equals_full_render_typing_quiet_100_a: "typing-quiet" at 1.0, frames 0..100;
    render_region_equals_full_render_typing_quiet_100_b: "typing-quiet" at 1.0, frames 100..200;
    render_region_equals_full_render_typing_quiet_100_c: "typing-quiet" at 1.0, frames 200..300;
    render_region_equals_full_render_asleep_100_a: "asleep" at 1.0, frames 0..100;
    render_region_equals_full_render_asleep_100_b: "asleep" at 1.0, frames 100..200;
    render_region_equals_full_render_asleep_100_c: "asleep" at 1.0, frames 200..300;
    render_region_equals_full_render_christmas_125_a: "christmas" at 1.25, frames 0..100;
    render_region_equals_full_render_christmas_125_b: "christmas" at 1.25, frames 100..200;
    render_region_equals_full_render_christmas_125_c: "christmas" at 1.25, frames 200..300;
    render_region_equals_full_render_new_year_chase_100_a: "newYear-chase" at 1.0, frames 0..100;
    render_region_equals_full_render_new_year_chase_100_b: "newYear-chase" at 1.0, frames 100..200;
    render_region_equals_full_render_new_year_chase_100_c: "newYear-chase" at 1.0, frames 200..300;
    render_region_equals_full_render_new_year_slow_fade_100_a: "newYear-slowFade" at 1.0, frames 0..100;
    render_region_equals_full_render_new_year_slow_fade_100_b: "newYear-slowFade" at 1.0, frames 100..200;
    render_region_equals_full_render_new_year_slow_fade_100_c: "newYear-slowFade" at 1.0, frames 200..300;
    render_region_equals_full_render_new_year_waves_125_a: "newYear-waves" at 1.25, frames 0..100;
    render_region_equals_full_render_new_year_waves_125_b: "newYear-waves" at 1.25, frames 100..200;
    render_region_equals_full_render_new_year_waves_125_c: "newYear-waves" at 1.25, frames 200..300;
    render_region_equals_full_render_idle_150: "idle" at 1.5, frames 0..100;
    render_region_equals_full_render_typing_200: "typing" at 2.0, frames 0..100;
}

/// A cat that didn't move between two frames: no damage, so the frame is neither drawn nor
/// presented. The same list, a list drawn again from the same step (the memos hand back the very
/// same parts), and an equal list built apart (compared node by node) are all empty.
#[test]
fn unchanged_frames_are_empty_damage() {
    let fonts = fonts();
    let (bounds, w, h, base) = viewport(LARGE, 1.25);
    let mut live = Live::new(&scene("idle"), bounds, 1.25);
    for _ in 0..5 {
        live.step();
    }
    let shown = live.renderer.display_list().clone();
    assert_eq!(damage(&shown, &shown, base, &*fonts), Damage::Empty);

    // The same step drawn again: the clock didn't move, so neither did the cat.
    let frame = live.session.step_to(live.t);
    live.renderer.apply(&frame, &live.session, DESKTOP);
    let again = live.renderer.display_list();
    assert_eq!(damage(&shown, again, base, &*fonts), Damage::Empty);

    // A second renderer fed the same steps: equal, but no part shared.
    let mut twin = Live::new(&scene("idle"), bounds, 1.25);
    for _ in 0..5 {
        twin.step();
    }
    assert_eq!(
        damage(&shown, twin.renderer.display_list(), base, &*fonts),
        Damage::Empty
    );

    // Through the tracker: the first frame is whole, a still one is empty.
    let mut tracker = DamageTracker::new();
    assert_eq!(tracker.next(&shown, (w, h), base, &*fonts), Damage::Full);
    assert_eq!(tracker.next(again, (w, h), base, &*fonts), Damage::Empty);

    // A moving cat isn't.
    let moved = live.step().clone();
    assert!(matches!(
        tracker.next(&moved, (w, h), base, &*fonts),
        Damage::Rects(_)
    ));
}

/// A window moved between a 100 % and a 150 % display, then resized (Review Focus 4): each change
/// redraws the whole target at its new size, the frames after it are dirty rects again, and no
/// stale pixel is left.
#[test]
fn scale_change_forces_full_redraw() {
    let fonts = fonts();
    let (bounds, w, h, _) = viewport(LARGE, 1.0);
    let mut live = Live::new(&scene("idle"), bounds, 1.0);
    let mut tracker = DamageTracker::new();
    let mut cache = Cache::new();
    let mut target = Pixmap::new(w, h).unwrap();
    for (pt, scale) in [
        (LARGE, 1.0),
        (LARGE, 1.5),
        (LARGE, 1.0),
        (140.0, 1.0),
        (140.0, 1.25),
    ] {
        let (bounds, w, h, base) = viewport(pt, scale);
        live.renderer.layout(bounds, scale);
        if (target.width(), target.height()) != (w, h) {
            target = Pixmap::new(w, h).unwrap();
        }
        for i in 0..20 {
            let list = live.step();
            let d = tracker.next(list, (w, h), base, &*fonts);
            if i == 0 {
                assert_eq!(d, Damage::Full, "{pt} pt at {scale}: a new scale or size");
            } else {
                assert!(
                    matches!(d, Damage::Rects(_) | Damage::Empty),
                    "{pt} pt at {scale}: frame {i}"
                );
            }
            render_region(list, &mut target, base, &*fonts, &mut cache, &d);
            assert!(
                target.data() == fresh(list, w, h, base).data(),
                "{pt} pt at {scale}: frame {i} has stale pixels"
            );
        }
    }

    // The same size under another canvas transform (the rows cut at the top) is a new picture
    // too, and so are other fonts.
    let list = live.step().clone();
    let (_, w2, h2, base2) = viewport(140.0, 1.25);
    assert!(matches!(
        tracker.next(&list, (w2, h2), base2, &*fonts),
        Damage::Rects(_)
    ));
    assert_eq!(tracker.next(&list, (w2, h2), base2, &*fonts), Damage::Empty);
    let moved = base2.post_translate(0.0, -0.5);
    assert_eq!(tracker.next(&list, (w2, h2), moved, &*fonts), Damage::Full);
    let other = BundledFonts::load();
    assert_eq!(tracker.next(&list, (w2, h2), moved, &other), Damage::Full);
    // After the target's pixels were lost (a window shown again), everything once more.
    tracker.reset();
    assert_eq!(tracker.next(&list, (w2, h2), moved, &other), Damage::Full);
}
