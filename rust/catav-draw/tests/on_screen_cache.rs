//! The static-subtree cache in the live app's configuration (`RenderOptions { on_screen: true,
//! text: true }`): parity renders only `on_screen: false`, so this is where the screen's frames
//! are held to the cache's promise that a kept bitmap is never stale.
//!
//! Each frame of a run is rasterized twice, with the cache warmed by every frame before it and
//! with a fresh one, and the two must be the same bytes. The runs press, light (a pressed key
//! glows on screen) and release keys (the release fade redraws the cap frame by frame), with
//! pop-up bubbles; and light the New Year garland, whose bulbs' glows change only their opacity,
//! which a kept bitmap is composited at without being drawn again.
//!
//! Text is drawn by a stub that fills a box per character, so labels and bubble letters are in
//! the pixels without depending on the system's fonts.

mod support;

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::senses::local_time::LocalTime;
use catav_core::geom::Rect;
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::new_year::new_year_module::NewYearModule;
use catav_core::session::CatSession;
use catav_draw::display_list::{Node, NodeId, TextRun};
use catav_draw::raster::{self, Cache, Fonts, text};
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::CatTheme;
use std::sync::Arc;
use tiny_skia::{Path, PathBuilder, Pixmap, Rect as SkRect, Transform};

const ON_SCREEN: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: false,
};

/// Fonts whose glyphs are boxes: each character a box 0.42 em wide and 0.7 em tall on the
/// baseline, every 0.6 em, laid out as `CATextLayer` lays a line out.
struct Boxes;

impl Boxes {
    const ADVANCE: f32 = 0.6;
}

impl Fonts for Boxes {
    fn glyph_paths(&self, run: &TextRun) -> Vec<Path> {
        let width = self.line_width(run);
        let ts = text::line_transform(run, width, 0.8 * run.size);
        let em = run.size;
        (0..run.text.chars().count())
            .filter_map(|i| {
                let x = i as f32 * Self::ADVANCE * em;
                let r = SkRect::from_xywh(x + 0.09 * em, 0.0, 0.42 * em, 0.7 * em)?;
                PathBuilder::from_rect(r).transform(ts)
            })
            .collect()
    }

    fn line_width(&self, run: &TextRun) -> f32 {
        run.text.chars().count() as f32 * Self::ADVANCE * run.size
    }
}

/// The app's Large view (240 pt at scale 2), labels at full opacity: 480 × 412 px, the canvas
/// bottom-aligned.
const SIZE: f64 = 240.0;

fn base() -> Transform {
    let h = SIZE * 172.0 / 200.0 * 2.0;
    let s = (2.0 * SIZE / 200.0) as f32;
    Transform::from_row(s, 0.0, 0.0, s, 0.0, -(h - h.floor()) as f32)
}

struct Run {
    session: CatSession,
    renderer: Renderer,
    fonts: Arc<Boxes>,
    warm: Cache,
}

impl Run {
    fn new(config: BrainConfig) -> Run {
        let catalog = BehaviorCatalog::standard();
        let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
        let session = CatSession::new(geometry.clone(), config, None, catalog.clone());
        let fonts = Arc::new(Boxes);
        let mut renderer = Renderer::new(CatTheme::INK, geometry, &catalog);
        renderer.set_fonts(fonts.clone());
        renderer.layout(Rect::new(0.0, 0.0, SIZE, SIZE * 172.0 / 200.0), 2.0);
        Run {
            session,
            renderer,
            fonts,
            warm: Cache::new(),
        }
    }

    /// Steps to `t`, draws, and rasterizes with the warm cache and with a fresh one: the frame
    /// must come out the same.
    fn frame(&mut self, t: f64) {
        let frame = self.session.step_to(t);
        self.renderer.apply(&frame, &self.session, ON_SCREEN);
        let list = self.renderer.display_list();
        let draw = |cache: &mut Cache| {
            let mut target = Pixmap::new(480, 412).unwrap();
            raster::render(list, &mut target, base(), &*self.fonts, cache);
            target
        };
        let warm = draw(&mut self.warm);
        let fresh = draw(&mut Cache::new());
        assert!(
            warm.data() == fresh.data(),
            "at {t:.3} s the warm cache drew other pixels than a fresh one"
        );
    }

    fn key(&mut self, kind: KeyEventKind, code: KeyCode, chars: &str) {
        self.session.handle(KeyEvent {
            characters: chars.to_string(),
            ..KeyEvent::new(kind, code, 0.0)
        });
    }
}

fn key_index(code: KeyCode) -> u32 {
    KeyboardGeometry::make(PhysicalLayout::Ansi)
        .keys
        .iter()
        .position(|k| k.code == code)
        .unwrap() as u32
}

/// Typing on screen: pressed caps glow and drop, released ones fade back, bubbles pop up over
/// them with their letters. Every frame drawn from the warm cache is the frame drawn afresh, and
/// a cap is drawn again when its paw presses it, when it comes up and while it fades, and not
/// while it is held or once it has faded.
#[test]
fn on_screen_typing_draws_from_the_cache_as_afresh() {
    let mut run = Run::new(BrainConfig::new());
    let a = NodeId::indexed("keyCap", key_index(KeyCode::A));
    let down = |run: &Run| run.renderer.cat().down_keys().contains(&KeyCode::A);
    let mut t = 0.0;
    let mut step = |run: &mut Run| {
        t += 1.0 / 30.0;
        run.frame(t);
    };
    for _ in 0..3 {
        step(&mut run);
    }
    assert_eq!(run.warm.static_draws(a), 1, "drawn once, then kept");
    // The paw reaches the key a few frames after the press.
    run.key(KeyEventKind::Down, KeyCode::A, "a");
    let mut frames = 0;
    while !down(&run) {
        step(&mut run);
        frames += 1;
        assert!(frames < 30, "the paw never pressed A");
    }
    assert_eq!(run.warm.static_draws(a), 2, "pressed: drawn again");
    step(&mut run);
    step(&mut run);
    assert!(down(&run));
    assert_eq!(run.warm.static_draws(a), 2, "held: kept");
    assert!(run.renderer.cat().popup_count() > 0, "its bubble is up");
    // Up, and another key: A's release fade runs while S's bubble pops up.
    run.key(KeyEventKind::Up, KeyCode::A, "a");
    run.key(KeyEventKind::Down, KeyCode::S, "s");
    let mut frames = 0;
    while down(&run) {
        step(&mut run);
        frames += 1;
        assert!(frames < 30, "A never came up");
    }
    assert_eq!(run.warm.static_draws(a), 3, "released: drawn again");
    step(&mut run);
    step(&mut run);
    assert_eq!(run.warm.static_draws(a), 5, "fading: drawn frame by frame");
    run.key(KeyEventKind::Up, KeyCode::S, "s");
    // The fade (0.22 s) ends; then the cap is kept again.
    for _ in 0..8 {
        step(&mut run);
    }
    let settled = run.warm.static_draws(a);
    for _ in 0..3 {
        step(&mut run);
    }
    assert_eq!(run.warm.static_draws(a), settled, "faded: kept again");
}

/// The opacity of the group named `id`.
fn opacity(run: &Run, id: NodeId) -> Option<f32> {
    match support::find(&run.renderer.display_list().root, id) {
        Some(Node::Group { opacity, .. }) => Some(*opacity),
        _ => None,
    }
}

/// The New Year garland on screen, its bulbs chasing: a bulb's glow, which only changes its
/// opacity, is drawn once and composited at each new opacity, exactly as drawn afresh.
#[test]
fn on_screen_garland_bulbs_fade_from_their_bitmaps() {
    let mut config = BrainConfig::new();
    config.set_sleep_delay(900.0);
    config.modules.set(NewYearModule::WHEN, 2.0);
    config.modules.set(NewYearModule::LIGHT_MODE, 4.0);
    config.modules.set_on(ModuleID::NEW_YEAR, true);
    let mut run = Run::new(config);
    run.session.receive(&LocalTime::new(12, 28, 43200.0, false));
    let glow = NodeId::indexed("bulbGlow", 0);
    let mut t = 0.0;
    let mut seen = vec![];
    for _ in 0..24 {
        t += 1.0 / 15.0;
        run.frame(t);
        if let Some(o) = opacity(&run, glow) {
            seen.push(o);
        }
    }
    assert!(!seen.is_empty(), "the garland is up");
    let first = seen.iter().position(|o| *o > 0.0).expect("the bulb lights");
    assert!(
        seen[first..].windows(2).any(|w| w[0] != w[1]),
        "the bulb's glow changes: {seen:?}"
    );
    assert_eq!(
        run.warm.static_draws(glow),
        1,
        "its bitmap is drawn once: {seen:?}"
    );
}
