//! `catav-snap review [--parity <dir>] [--size <pt>] [--out <dir>]` (`make snap-review`): sheets
//! for a person to look the phase-2 match over, from a parity run's frames (`make snap-parity`,
//! `build/parity/{swift,rust}/<size>/`, 240 pt by default) into `build/parity/review/`:
//!
//! - `overview.png`: every scene (and gallery look) as a small Swift | Rust | difference triple;
//! - `scenes/<scene>.png` and `gallery/<look>.png`: each scene's least-matching frame (its worst
//!   2×2 block) at full size, Swift | Rust | difference ×4, with the metric's numbers;
//! - `on-screen/*.png`: what only the app shows (pop-ups, a yielding bubble, the Zzz, a released
//!   key fading, glows and ground shadows), drawn by Rust alone: catsnap's `render(in:)` can't
//!   show Core Animation's animations, so there is no Swift picture to set beside them;
//! - `README.md`: what each file is.
//!
//! Labels are drawn with the Mac's system font (none without it).

use crate::compare;
use crate::scenarios;
use crate::snap::Snapshot;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::geom::Rect;
use catav_core::input::key_event::{KeyEvent, KeyEventKind};
use catav_core::keyboard::demo_keys::DemoKeys;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::keyboard_backlight::keyboard_backlight_module::KeyboardBacklightModule;
use catav_core::session::CatSession;
use catav_draw::color::RGBA;
use catav_draw::display_list::{Align, DisplayList, FontKind, Node, NodeId, TextRun};
use catav_draw::fonts::{Fonts, MacFonts, NoText};
use catav_draw::parity::{self, BLOCK_LIMIT, MEAN_LIMIT, ParityResult};
use catav_draw::raster::{self, Cache};
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::CatTheme;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiny_skia::{Color, Pixmap, Transform};

/// The sheets' light gray, under every picture so dark fur shows.
const BACK: [u8; 3] = [224, 224, 224];
const PAPER: [u8; 3] = [250, 250, 250];
const INK: u32 = 0x1C1C1E;
const GREEN: u32 = 0x1E7B34;
const RED: u32 = 0xB3261E;

pub fn run(args: &[String]) -> i32 {
    let mut parity_dir = PathBuf::from("build/parity");
    let mut size = "240".to_string();
    let mut out = PathBuf::from("build/parity/review");
    let mut i = 0;
    while i < args.len() {
        let v = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--parity" => parity_dir = PathBuf::from(v),
            "--size" => size = v,
            "--out" => out = PathBuf::from(v),
            other => {
                eprintln!("catav-snap review: unknown argument {other}");
                return 2;
            }
        }
        i += 2;
    }
    let Some(snapshot) = size.parse::<f64>().ok().and_then(Snapshot::new) else {
        eprintln!("catav-snap review: --size {size} isn't a size in points");
        return 2;
    };
    match review(&parity_dir, &size, snapshot, &out) {
        Ok(files) => {
            println!("wrote {} files into {}", files, out.display());
            0
        }
        Err(e) => {
            eprintln!("catav-snap review: {e}");
            1
        }
    }
}

/// A scene's frame held to the metric.
struct Compared {
    /// The frame (`typing-07`, `gallery/<look>/idle-03`) and its scene (`typing`, …).
    name: String,
    scene: String,
    swift: Pixmap,
    rust: Pixmap,
    result: ParityResult,
}

/// Writes every sheet; returns how many files.
fn review(parity_dir: &Path, size: &str, snapshot: Snapshot, out: &Path) -> Result<usize, String> {
    let (swift, rust) = (
        parity_dir.join("swift").join(size),
        parity_dir.join("rust").join(size),
    );
    let names = compare::frames(&rust, &parity_dir.join("diff"))?;
    if names.is_empty() {
        return Err(format!(
            "no frames in {}: run `make snap-parity` (SIZES={size}, THEMES=gallery) first",
            rust.display()
        ));
    }
    for dir in ["scenes", "gallery", "on-screen"] {
        let _ = std::fs::remove_dir_all(out.join(dir));
        std::fs::create_dir_all(out.join(dir)).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    let fonts = Label::new();
    // Each scene's least-matching frame.
    let mut worst: Vec<Compared> = vec![];
    for name in &names {
        let scene = name.rsplit_once('-').map_or(name.as_str(), |(s, _)| s);
        let load = |dir: &Path| {
            Pixmap::load_png(dir.join(format!("{name}.png")))
                .map_err(|e| format!("{}/{name}.png: {e}", dir.display()))
        };
        let (a, b) = (load(&swift)?, load(&rust)?);
        let rects = compare::read_text_rects(&rust.join(format!("{name}.text.json")))?;
        let result = parity::compare(&a, &b, &rects);
        let compared = Compared {
            name: name.clone(),
            scene: scene.to_string(),
            swift: a,
            rust: b,
            result,
        };
        match worst.iter_mut().find(|c| c.scene == scene) {
            Some(c) if c.result.worst_block >= result.worst_block => {}
            Some(c) => *c = compared,
            None => worst.push(compared),
        }
    }
    let catalog = BehaviorCatalog::standard();
    let order: Vec<String> = scenarios::list(&catalog)
        .iter()
        .map(|n| crate::snap::safe(n))
        .chain(scenarios::gallery_themes().iter().map(|(_, t)| {
            format!(
                "gallery/{}/idle",
                crate::snap::safe(&scenarios::theme_arg(t))
            )
        }))
        .collect();
    let rank = |c: &Compared| {
        order
            .iter()
            .position(|o| *o == c.scene)
            .unwrap_or(usize::MAX)
    };
    worst.sort_by_key(rank);
    let mut files = 0;
    for c in &worst {
        let scene = c.scene.as_str();
        let file = match scene.strip_prefix("gallery/") {
            Some(look) => out
                .join("gallery")
                .join(format!("{}.png", look.trim_end_matches("/idle"))),
            None => out.join("scenes").join(format!("{scene}.png")),
        };
        save(&scene_sheet(c, &fonts), &file)?;
        files += 1;
    }
    save(&overview(&worst, size, &fonts), &out.join("overview.png"))?;
    files += 1;
    let shots = on_screen(snapshot, &fonts);
    for (file, sheet) in &shots {
        save(sheet, &out.join("on-screen").join(file))?;
        files += 1;
    }
    std::fs::write(out.join("README.md"), readme(&worst, size, &shots))
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(files + 1)
}

fn save(p: &Pixmap, path: &Path) -> Result<(), String> {
    p.save_png(path)
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn verdict(r: &ParityResult) -> (&'static str, u32) {
    if r.passes {
        ("matches", GREEN)
    } else {
        ("misses the metric", RED)
    }
}

/// Swift | Rust | difference ×4 at full size, under a title with the metric's numbers.
fn scene_sheet(c: &Compared, fonts: &Label) -> Pixmap {
    let (w, h) = (c.swift.width(), c.swift.height());
    let (gap, top) = (16, 92);
    let mut sheet = blank(3 * w + 4 * gap, h + top + gap, PAPER);
    let (word, color) = verdict(&c.result);
    let frame = c.name.rsplit_once('-').map_or("", |(_, n)| n);
    let title = format!("{}: frame {frame}", c.scene);
    fonts.draw(
        &mut sheet,
        (gap as f32, 10.0),
        Style(22.0, INK, 0.3),
        &title,
    );
    let numbers = format!(
        "{word}: worst 2×2 block {:.2}/255 (limit {BLOCK_LIMIT:.0}), mean {:.3}/255 (limit {MEAN_LIMIT}); the scene's least-matching frame",
        c.result.worst_block, c.result.mean
    );
    fonts.draw(
        &mut sheet,
        (gap as f32, 40.0),
        Style(15.0, color, 0.0),
        &numbers,
    );
    let panels = [
        ("Swift (the reference)", over(&c.swift, BACK)),
        ("Rust", over(&c.rust, BACK)),
        ("Difference ×4 (black: none)", difference(&c.swift, &c.rust)),
    ];
    for (i, (caption, img)) in panels.iter().enumerate() {
        let x = gap + i as u32 * (w + gap);
        fonts.draw(
            &mut sheet,
            (x as f32, 66.0),
            Style(14.0, INK, 0.23),
            caption,
        );
        paste(&mut sheet, img, x, top);
    }
    sheet
}

/// Every scene as a small Swift | Rust | difference triple, 6 to a row.
fn overview(worst: &[Compared], size: &str, fonts: &Label) -> Pixmap {
    const COLUMNS: u32 = 6;
    const SHRINK: u32 = 4;
    let (w, h) = (
        worst[0].swift.width() / SHRINK,
        worst[0].swift.height() / SHRINK,
    );
    let (gap, label, top) = (3, 18, 70);
    let cell_w = 3 * w + 2 * gap + 14;
    let cell_h = h + label + 10;
    let rows = (worst.len() as u32).div_ceil(COLUMNS);
    let mut sheet = blank(COLUMNS * cell_w + 14, top + rows * cell_h + 10, PAPER);
    let passing = worst.iter().filter(|c| c.result.passes).count();
    fonts.draw(
        &mut sheet,
        (14.0, 10.0),
        Style(24.0, INK, 0.3),
        &format!(
            "Swift | Rust | difference, at {size} pt: {passing} of {} scenes match",
            worst.len()
        ),
    );
    fonts.draw(&mut sheet, (14.0, 42.0), Style(14.0, INK, 0.0), "Each cell: Swift's catsnap (left), the Rust renderer (middle), their difference ×4 (right, black where they agree), \
         for the scene's least-matching frame.");
    for (i, c) in worst.iter().enumerate() {
        let (col, row) = (i as u32 % COLUMNS, i as u32 / COLUMNS);
        let (x, y) = (14 + col * cell_w, top + row * cell_h);
        let scene = c
            .scene
            .strip_prefix("gallery/")
            .map_or(c.scene.clone(), |s| {
                format!("gallery {}", s.trim_end_matches("/idle"))
            });
        let (mark, color) = if c.result.passes {
            ("✓", GREEN)
        } else {
            ("✗", RED)
        };
        fonts.draw(
            &mut sheet,
            (x as f32, y as f32),
            Style(12.0, color, 0.3),
            mark,
        );
        fonts.draw(
            &mut sheet,
            (x as f32 + 14.0, y as f32 + 1.0),
            Style(11.0, INK, 0.0),
            &scene,
        );
        let panels = [
            shrink(&over(&c.swift, BACK), SHRINK),
            shrink(&over(&c.rust, BACK), SHRINK),
            shrink(&difference(&c.swift, &c.rust), SHRINK),
        ];
        for (k, p) in panels.iter().enumerate() {
            paste(&mut sheet, p, x + k as u32 * (w + gap), y + label);
        }
    }
    sheet
}

/// A picture over an opaque background.
fn over(p: &Pixmap, back: [u8; 3]) -> Pixmap {
    let mut out = p.clone();
    for px in out.data_mut().chunks_exact_mut(4) {
        let a = px[3] as u32;
        for c in 0..3 {
            px[c] = (px[c] as u32 + back[c] as u32 * (255 - a) / 255).min(255) as u8;
        }
        px[3] = 255;
    }
    out
}

/// Each pixel's largest channel difference (alpha included) ×4, on black.
fn difference(a: &Pixmap, b: &Pixmap) -> Pixmap {
    let mut out = Pixmap::new(a.width(), a.height()).expect("sized");
    for ((o, p), q) in out
        .data_mut()
        .chunks_exact_mut(4)
        .zip(a.data().chunks_exact(4))
        .zip(b.data().chunks_exact(4))
    {
        let d = |c: usize| (p[c].abs_diff(q[c]) as u32 * 4).min(255) as u8;
        o.copy_from_slice(&[d(0).max(d(3)), d(1).max(d(3)), d(2).max(d(3)), 255]);
    }
    out
}

/// `p` averaged over `k` × `k` blocks (opaque pictures).
fn shrink(p: &Pixmap, k: u32) -> Pixmap {
    let (w, h) = (p.width() / k, p.height() / k);
    let mut out = Pixmap::new(w, h).expect("sized");
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for dy in 0..k {
                for dx in 0..k {
                    let i = (((y * k + dy) * p.width()) + x * k + dx) as usize * 4;
                    for (c, s) in sum.iter_mut().enumerate() {
                        *s += p.data()[i + c] as u32;
                    }
                }
            }
            let n = k * k;
            let j = (y * w + x) as usize * 4;
            for (o, s) in out.data_mut()[j..j + 4].iter_mut().zip(sum) {
                *o = ((s + n / 2) / n) as u8;
            }
        }
    }
    out
}

fn blank(w: u32, h: u32, color: [u8; 3]) -> Pixmap {
    let mut p = Pixmap::new(w, h).expect("sized");
    p.fill(Color::from_rgba8(color[0], color[1], color[2], 255));
    p
}

/// Copies the opaque `src` into `dst` at (`x`, `y`), clipped.
fn paste(dst: &mut Pixmap, src: &Pixmap, x: u32, y: u32) {
    let dw = dst.width();
    for sy in 0..src.height() {
        let ty = y + sy;
        if ty >= dst.height() {
            break;
        }
        let n = src.width().min(dw.saturating_sub(x)) as usize * 4;
        let from = (sy * src.width()) as usize * 4;
        let to = (ty * dw + x) as usize * 4;
        dst.data_mut()[to..to + n].copy_from_slice(&src.data()[from..from + n]);
    }
}

/// A caption's size in pixels, color and weight (`NSFont.Weight`).
#[derive(Clone, Copy)]
struct Style(f32, u32, f32);

/// Captions in the system font.
struct Label {
    fonts: Box<dyn Fonts>,
}

impl Label {
    fn new() -> Label {
        Label {
            fonts: match MacFonts::load() {
                Some(f) => Box::new(f),
                None => Box::new(NoText),
            },
        }
    }

    /// `text` with its top-left at `at` (pixels).
    fn draw(&self, target: &mut Pixmap, at: (f32, f32), style: Style, text: &str) {
        let (x, y) = at;
        let Style(size, color, weight) = style;
        let run = TextRun {
            id: NodeId::new("label"),
            text: text.to_string(),
            font: FontKind::System,
            size,
            weight,
            color: RGBA::hex(color, 1.0),
            frame: Rect::new(x as f64, y as f64, 4000.0, size as f64 * 1.3),
            align: Align::Left,
            upright: true,
        };
        let list = DisplayList {
            root: Node::group(NodeId::new("labels"), vec![Node::Text(run)]),
        };
        raster::render(
            &list,
            target,
            Transform::identity(),
            &*self.fonts,
            &mut Cache::new(),
        );
    }
}

// MARK: - On screen

const ON_SCREEN: RenderOptions = RenderOptions {
    on_screen: true,
    text: true,
    core_animation: false,
};
const RENDER_IN: RenderOptions = RenderOptions {
    on_screen: false,
    text: true,
    core_animation: false,
};

/// The app's view: a session stepped at 60 fps, drawn as on screen, and (for comparison) as
/// catsnap's `render(in:)` draws the same frames.
struct Live {
    session: CatSession,
    screen: Renderer,
    catsnap: Renderer,
    fonts: Arc<dyn Fonts + Send + Sync>,
    snapshot: Snapshot,
    cache: Cache,
}

impl Live {
    fn new(config: BrainConfig, snapshot: Snapshot) -> Live {
        let catalog = BehaviorCatalog::standard();
        let geometry = KeyboardGeometry::make(PhysicalLayout::Ansi);
        let session = CatSession::new(geometry.clone(), config, None, catalog.clone());
        let fonts: Arc<dyn Fonts + Send + Sync> = match MacFonts::load() {
            Some(f) => Arc::new(f),
            None => Arc::new(NoText),
        };
        let renderer = || {
            let mut r = Renderer::new(CatTheme::INK, geometry.clone(), &catalog);
            r.set_fonts(fonts.clone());
            r.layout(snapshot.bounds, Snapshot::SCALE);
            r
        };
        Live {
            session,
            screen: renderer(),
            catsnap: renderer(),
            fonts: fonts.clone(),
            snapshot,
            cache: Cache::new(),
        }
    }

    fn draw(&mut self, frame: &catav_core::cat::CatFrame) {
        self.screen.apply(frame, &self.session, ON_SCREEN);
        self.catsnap.apply(frame, &self.session, RENDER_IN);
    }

    /// Steps to `t` at 60 fps, each step drawn.
    fn until(&mut self, t: f64) {
        while self.session.now() + 1e-9 < t {
            let next = catav_core::math::min(self.session.now() + 1.0 / 60.0, t);
            let frame = self.session.step_to(next);
            self.draw(&frame);
        }
    }

    /// Steps at 60 fps until `n` bubbles show (at most a second).
    fn until_bubbles(&mut self, n: usize) {
        for _ in 0..60 {
            if self.screen.cat().popup_count() >= n {
                return;
            }
            let t = self.session.now() + 1.0 / 60.0;
            self.until(t);
        }
    }

    fn key(&mut self, kind: KeyEventKind, ch: char) {
        let code = DemoKeys::code(ch).expect("a demo key");
        self.session.handle(KeyEvent {
            characters: ch.to_string(),
            ..KeyEvent::new(kind, code, 0.0)
        });
    }

    fn picture(&mut self, renderer: bool) -> Pixmap {
        let mut image = Pixmap::new(self.snapshot.width, self.snapshot.height).expect("sized");
        let list = if renderer {
            self.screen.display_list()
        } else {
            self.catsnap.display_list()
        };
        raster::render(
            list,
            &mut image,
            self.snapshot.base(),
            &*self.fonts,
            &mut self.cache,
        );
        over(&image, BACK)
    }

    fn shot(&mut self, caption: String) -> (String, Pixmap) {
        (caption, self.picture(true))
    }
}

/// A strip of captioned pictures under a title and a line of explanation.
fn strip(title: &str, note: &str, shots: &[(String, Pixmap)], fonts: &Label) -> Pixmap {
    let (w, h) = (shots[0].1.width(), shots[0].1.height());
    let (gap, top) = (16, 92);
    let mut sheet = blank(shots.len() as u32 * (w + gap) + gap, h + top + gap, PAPER);
    fonts.draw(&mut sheet, (gap as f32, 10.0), Style(22.0, INK, 0.3), title);
    fonts.draw(&mut sheet, (gap as f32, 40.0), Style(15.0, INK, 0.0), note);
    for (i, (caption, img)) in shots.iter().enumerate() {
        let x = gap + i as u32 * (w + gap);
        fonts.draw(
            &mut sheet,
            (x as f32, 66.0),
            Style(14.0, INK, 0.23),
            caption,
        );
        paste(&mut sheet, img, x, top);
    }
    sheet
}

/// What only the app shows, drawn by Rust: `(file, sheet)`.
fn on_screen(snapshot: Snapshot, fonts: &Label) -> Vec<(String, Pixmap)> {
    let mut out = vec![];
    // A pop-up growing, settled and fading.
    let mut live = Live::new(BrainConfig::new(), snapshot);
    live.until(1.0);
    live.key(KeyEventKind::Down, 'h');
    live.until_bubbles(1);
    live.key(KeyEventKind::Up, 'h');
    let t0 = live.session.now();
    let mut shots = vec![];
    for at in [0.0, 0.04, 0.1, 0.3, 0.6, 0.72] {
        live.until(t0 + at);
        shots.push(live.shot(format!("the bubble {at:.2} s old")));
    }
    out.push((
        "popup.png".to_string(),
        strip(
            "On screen: a key's pop-up bubble",
            "It pops up over the key as the paw strikes (growing past full size, then settling), stays, and fades out by 0.77 s.",
            &shots,
            fonts,
        ),
    ));

    // A bubble yielding to the next one.
    let mut live = Live::new(BrainConfig::new(), snapshot);
    live.until(1.0);
    live.key(KeyEventKind::Down, 'h');
    live.until_bubbles(1);
    live.key(KeyEventKind::Up, 'h');
    live.until(live.session.now() + 0.25);
    let mut shots = vec![live.shot("before the next key".to_string())];
    live.key(KeyEventKind::Down, 'i');
    live.until_bubbles(2);
    live.key(KeyEventKind::Up, 'i');
    let t0 = live.session.now();
    for at in [0.0, 0.03, 0.06, 0.1] {
        live.until(t0 + at);
        shots.push(live.shot(format!("the new bubble {at:.2} s old")));
    }
    out.push((
        "yield.png".to_string(),
        strip(
            "On screen: a bubble yielding to the next",
            "When another key's bubble pops up, the last one fades out over 0.12 s.",
            &shots,
            fonts,
        ),
    ));

    // The Zzz while asleep.
    let mut live = Live::new(BrainConfig::new(), snapshot);
    if let Some(frame) = live.session.skip(150.0) {
        live.draw(&frame);
    }
    let t0 = live.session.now();
    let mut shots = vec![];
    for at in [0.4, 1.0, 1.6, 2.2, 2.8] {
        live.until(t0 + at);
        shots.push(live.shot(format!("{:.1} s on", at)));
    }
    out.push((
        "zzz.png".to_string(),
        strip(
            "On screen: the Zzz while the cat sleeps",
            "A Z rises and fades every 1.35 s, each larger than the last.",
            &shots,
            fonts,
        ),
    ));

    // A key released, fading back to its color.
    let mut live = Live::new(BrainConfig::new(), snapshot);
    live.until(1.0);
    live.key(KeyEventKind::Down, 'a');
    let a = DemoKeys::code('a').expect("a");
    let mut guard = 0;
    while !live.screen.cat().down_keys().contains(&a) && guard < 120 {
        let t = live.session.now() + 1.0 / 60.0;
        live.until(t);
        guard += 1;
    }
    let mut shots = vec![live.shot("held down".to_string())];
    live.until(live.session.now() + 0.2);
    live.key(KeyEventKind::Up, 'a');
    guard = 0;
    while live.screen.cat().down_keys().contains(&a) && guard < 120 {
        let t = live.session.now() + 1.0 / 60.0;
        live.until(t);
        guard += 1;
    }
    let t0 = live.session.now();
    for at in [0.0, 0.05, 0.1, 0.16, 0.3] {
        live.until(t0 + at);
        shots.push(live.shot(format!("{:.2} s after release", at)));
    }
    out.push((
        "release-fade.png".to_string(),
        strip(
            "On screen: a released key fading back",
            "A pressed key glows and drops; let go, its color eases back over 0.22 s (catsnap shows the end at once).",
            &shots,
            fonts,
        ),
    ));

    // Glows and ground shadows: on screen, and as catsnap draws the same moment.
    let mut config = BrainConfig::new();
    config.modules.set(KeyboardBacklightModule::MODE, 2.0);
    config.modules.set(KeyboardBacklightModule::BRIGHTNESS, 1.0);
    let mut live = Live::new(config, snapshot);
    live.until(1.0);
    for (i, ch) in "glow".chars().enumerate() {
        live.key(KeyEventKind::Down, ch);
        live.until(1.0 + 0.12 * (i + 1) as f64);
    }
    // Lit by now; one key held down to glow.
    live.until(2.5);
    live.key(KeyEventKind::Down, 'o');
    let o = DemoKeys::code('o').expect("o");
    for _ in 0..60 {
        if live.screen.cat().down_keys().contains(&o) {
            break;
        }
        let t = live.session.now() + 1.0 / 60.0;
        live.until(t);
    }
    let screen = live.picture(true);
    let catsnap = live.picture(false);
    out.push((
        "glows-and-shadows.png".to_string(),
        strip(
            "On screen: keycap glows, the backlight's spill and the ground shadows",
            "Core Animation draws these from their shadow paths; render(in:), which catsnap uses, ignores those paths.",
            &[
                ("on screen (the app)".to_string(), screen),
                ("catsnap's picture of the same moment".to_string(), catsnap),
            ],
            fonts,
        ),
    ));
    out
}

fn readme(worst: &[Compared], size: &str, shots: &[(String, Pixmap)]) -> String {
    let passing = worst.iter().filter(|c| c.result.passes).count();
    let mut s = String::new();
    let _ = writeln!(s, "# Phase 2 review sheets\n");
    let _ = writeln!(
        s,
        "The Rust renderer against Swift's catsnap at {size} pt, from the last `make snap-parity` run \
         (`build/parity/`). Rebuild these with `make snap-review`. {passing} of {} scenes match: each \
         frame is held to the parity metric, where every 2×2 block may differ by at most {BLOCK_LIMIT:.0} \
         of 255 levels and the mean difference may be at most {MEAN_LIMIT} levels. Text is left out of the \
         metric (the key letters show in the difference pictures: Swift lays them out with CoreText, Rust \
         from the same font files, a fraction of a pixel apart).\n",
        worst.len()
    );
    let _ = writeln!(s, "## Files\n");
    let _ = writeln!(
        s,
        "- `overview.png`: start here. Every scene and gallery look as a small Swift | Rust | difference \
         triple; the difference is ×4 on black, so black means they agree."
    );
    let _ = writeln!(
        s,
        "- `scenes/<scene>.png`: one sheet per scene at full size, Swift | Rust | difference ×4, showing the \
         scene's least-matching frame (the one with the largest block difference) and its numbers. Named \
         scenes come first (`typing`, `fallAsleep`, …), then `action-<activity>`, then `preview-<module>.<preview>`, \
         Settings' behavior previews."
    );
    let _ = writeln!(
        s,
        "- `gallery/<fur>-<eyes>-<accessory>-<keyboard>.png`: the idle cat in each of catsnap's gallery looks \
         (each fur, accessory, eye color and keyboard), same layout."
    );
    let _ = writeln!(
        s,
        "- `on-screen/`: what only the app shows, drawn by Rust alone. catsnap renders with `render(in:)`, \
         which can't show Core Animation's animations, so there is no Swift picture for these:"
    );
    for (file, _) in shots {
        let what = match file.as_str() {
            "popup.png" => "a key's pop-up bubble growing, settling and fading",
            "yield.png" => "a bubble fading out as the next key's bubble pops up",
            "zzz.png" => "the Zzz rising while the cat sleeps",
            "release-fade.png" => "a pressed key's glow, then its color easing back after release",
            "glows-and-shadows.png" => {
                "keycap glows, the backlight's spill and the ground shadows, beside catsnap's picture of the same moment"
            }
            _ => "",
        };
        let _ = writeln!(s, "  - `on-screen/{file}`: {what}.");
    }
    let _ = writeln!(
        s,
        "\nThe paper clip at rest at 140 pt is the one accepted difference (a single 2×2 block at 33 levels, at a \
         corner thinner than a pixel); it is listed in `rust/catav-snap/tests/known_deviations.txt`, with a zoomed \
         crop in `build/parity/diff/140/action-batPaperClip-02.zoom.png` after a run at 140 pt."
    );
    s
}
