//! `catsnap/main.swift`'s `Snap`: renders the cat in a scripted scene to PNG frames, as catsnap
//! does, through `CatSession` and the Rust renderer.
//!
//! The stepping is catsnap's, call for call:
//! - **Scenes:** events sorted by time; before each capture, every event due by then is applied
//!   after advancing to it (`advance(by: max(0, e.t − t))`), then the clock advances to the
//!   capture and the frame is snapshotted. Events after the last capture never apply.
//! - **Previews:** the player's skip (stepped at 10 fps, only its last step drawn), then 12
//!   frames at `skip + length·i/11`, advancing at 30 fps when the target is ahead. Frame 1 is
//!   the frame the skip drew.
//! - **Drawing:** the renderer's `apply` runs exactly when `CatView` ran its renderer: on every
//!   step of `advance(by:fps:)`, and on the last step of a skip. A snapshot draws the renderer's
//!   current list and steps nothing.
//! - **Pixels:** a `size`-point-wide view, `size·172/200` tall (not rounded), at scale 2
//!   ([`Snapshot`]).
//! - **Op streams** (`--ops <dir>`): instead of a PNG, each frame is written as the op stream
//!   that builds its display list in an empty layer executor ([`SnapView::ops`]), for the Mac's
//!   `LayerExecutor` to draw (`Catav -CatavLayerSnap`, `make ca-parity`).
//!
//! Not ported: `gallery` (only a contact sheet), `icon` (not the cat), the contact sheets, `--video`,
//! `--trace` and `--bg` (sheet backgrounds).

use crate::compare;
use crate::scenarios::{self, Scenario};
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::preview_player::PreviewPlayer;
use catav_core::cat::CatFrame;
use catav_core::geom::Rect;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::math::{max, min};
use catav_core::session::CatSession;
use catav_draw::display_list::DisplayList;
use catav_draw::fonts::{Fonts, MacFonts, NoText};
use catav_draw::layer_ops::LayerDiff;
use catav_draw::raster::{self, Cache};
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::{Accessory, CatTheme, EyeColor, FurColor, KeyboardFinish};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiny_skia::{Pixmap, Transform};

/// catsnap's picture is `CALayer.render(in:)`'s: no on-screen Core Animation. Text is drawn
/// (parity masks it by the rects it leaves).
pub const OPTIONS: RenderOptions = RenderOptions {
    on_screen: false,
    text: true,
    core_animation: false,
};

/// The geometry of catsnap's snapshot of a `size`-point-wide view: `frame = size × size·172/200`
/// (not rounded, `main.swift:52`), `snapshot(scale: 2)` (map §2.8).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Snapshot {
    /// The view's bounds, in points.
    pub bounds: Rect,
    /// `Int(bounds.width · 2)` × `Int(bounds.height · 2)` pixels.
    pub width: u32,
    pub height: u32,
    /// `frac(2H)`: the image is cut from the bottom of the view's `2H` rows, so the canvas's top
    /// sits this many rows above the image.
    pub offset: f64,
}

impl Snapshot {
    /// Pixels per point.
    pub const SCALE: f64 = 2.0;

    /// `None` when the image would be empty (`snapshot` returns nil).
    pub fn new(size: f64) -> Option<Snapshot> {
        let bounds = Rect::new(0.0, 0.0, size, size * 172.0 / 200.0);
        let (w, h) = (bounds.width() * Self::SCALE, bounds.height() * Self::SCALE);
        // `Int(x)`, then `guard w > 0, h > 0`.
        if !(w >= 1.0 && h >= 1.0 && w < u32::MAX as f64 && h < u32::MAX as f64) {
            return None;
        }
        Some(Snapshot {
            bounds,
            width: w as u32,
            height: h as u32,
            offset: h - h.floor(),
        })
    }

    /// Canvas units to pixels: `scale(2k)` with `k = W/200`, then up by `offset` rows. The view's
    /// canvas sits at `(0, H)` flipped (`scale(k, −k)`) in a y-up context `floor(2H)` px tall, so
    /// canvas y lands on row `2k·y − frac(2H)`.
    pub fn base(&self) -> Transform {
        let s = (Self::SCALE * self.bounds.width() / 200.0) as f32;
        Transform::from_row(s, 0.0, 0.0, s, 0.0, -self.offset as f32)
    }
}

/// What steps the view's cat: a scene's session, or a preview player's.
pub trait Stepper {
    fn session(&self) -> &CatSession;
    /// One step of `advance(by:fps:)`: the clock moves on by `d` (`manualTime += d`) and the
    /// cat steps there.
    fn step(&mut self, d: f64) -> CatFrame;
}

impl Stepper for CatSession {
    fn session(&self) -> &CatSession {
        self
    }

    fn step(&mut self, d: f64) -> CatFrame {
        let t = self.now() + d;
        self.step_to(t)
    }
}

impl Stepper for PreviewPlayer {
    fn session(&self) -> &CatSession {
        PreviewPlayer::session(self)
    }

    fn step(&mut self, d: f64) -> CatFrame {
        PreviewPlayer::step(self, d)
    }
}

/// A captured frame: the image, where its text is (pixels), and the props it shows.
pub struct Frame {
    pub image: Pixmap,
    pub text_rects: Vec<Rect>,
    /// The ids of the props in the last drawn pose (none before the first frame is drawn).
    pub props: Vec<String>,
}

/// A captured frame as an op stream (`--ops`): what draws it, where its text is (pixels of the
/// frame's image), and the props it shows.
pub struct OpsFrame {
    /// The full stream of a fresh `LayerDiff`: the ops that build the frame's display list in an
    /// executor holding nothing but its canvas.
    pub stream: Vec<u8>,
    pub text_rects: Vec<Rect>,
    pub props: Vec<String>,
}

/// catsnap's `CatView` on a manual clock: the cat, the renderer it drives, and the snapshot.
pub struct SnapView<C: Stepper> {
    pub cat: C,
    renderer: Renderer,
    snapshot: Snapshot,
    /// How frames are drawn: [`OPTIONS`] unless [`SnapView::with_options`] says otherwise.
    options: RenderOptions,
    fonts: Box<dyn Fonts>,
    cache: Cache,
    /// How many frames the renderer has drawn (`apply` calls).
    drawn: usize,
    /// The props of the last drawn frame's pose.
    props: Vec<String>,
}

impl<C: Stepper> SnapView<C> {
    /// `CatView(…)` with its frame set and laid out (`layoutSubtreeIfNeeded`, scale 2 without a
    /// window).
    pub fn new(cat: C, theme: CatTheme, catalog: &BehaviorCatalog, snapshot: Snapshot) -> Self {
        let geometry = cat.session().cat().geometry().clone();
        let mut renderer = Renderer::new(theme, geometry, catalog);
        renderer.layout(snapshot.bounds, Snapshot::SCALE);
        SnapView {
            cat,
            renderer,
            snapshot,
            options: OPTIONS,
            fonts: fonts(),
            cache: Cache::new(),
            drawn: 0,
            props: vec![],
        }
    }

    /// The same view drawing with `options` (the regression hashes draw without text).
    pub fn with_options(mut self, options: RenderOptions) -> Self {
        self.options = options;
        self
    }

    /// How many frames the renderer has drawn.
    pub fn drawn(&self) -> usize {
        self.drawn
    }

    /// Hands a drawn step to the renderer (`CatView.step(to:render: true)`'s drawing).
    pub fn draw(&mut self, frame: &CatFrame) {
        self.renderer.apply(frame, self.cat.session(), self.options);
        self.drawn += 1;
        self.props = frame.pose.props.iter().map(|p| p.id.to_string()).collect();
    }

    /// `advance(by:fps:)`: `by` seconds in steps of `1/fps`, the last one shorter, each drawn.
    pub fn advance(&mut self, by: f64, fps: f64) {
        let dt = 1.0 / fps;
        let mut remaining = by;
        while remaining > 1e-9 {
            let d = min(dt, remaining);
            let frame = self.cat.step(d);
            self.draw(&frame);
            remaining -= d;
        }
    }

    /// The renderer's current list, laid out as [`SnapView::snapshot`] draws it.
    pub fn display_list(&mut self) -> &DisplayList {
        self.renderer.layout(self.snapshot.bounds, Snapshot::SCALE);
        self.renderer.display_list()
    }

    /// The frame [`SnapView::snapshot`] would draw, as the op stream that builds it in an empty
    /// executor, with the same list's text rects and the same props.
    pub fn ops(&mut self) -> OpsFrame {
        let (base, props) = (self.snapshot.base(), self.props.clone());
        let list = self.display_list();
        let mut stream = vec![];
        LayerDiff::new().ops(list, &mut stream);
        OpsFrame {
            stream,
            text_rects: list.text_rects(base),
            props,
        }
    }

    /// `snapshot(scale: 2)`: the renderer's current picture (`layout`, then `render(in:)`).
    pub fn snapshot(&mut self) -> Frame {
        self.renderer.layout(self.snapshot.bounds, Snapshot::SCALE);
        let mut image = Pixmap::new(self.snapshot.width, self.snapshot.height)
            .expect("Snapshot sizes are positive");
        let base = self.snapshot.base();
        let list = self.renderer.display_list();
        raster::render(list, &mut image, base, &*self.fonts, &mut self.cache);
        Frame {
            image,
            text_rects: list.text_rects(base),
            props: self.props.clone(),
        }
    }
}

/// The Mac's system fonts, or none (text is excluded from parity, so frames still compare).
fn fonts() -> Box<dyn Fonts> {
    match MacFonts::load() {
        Some(f) => Box::new(f),
        None => {
            eprintln!("catav-snap: the system fonts can't be read; drawing without text");
            Box::new(NoText)
        }
    }
}

/// Runs `scenario` from time 0 and captures its frames, as `Snap.run` does.
pub fn run_scenario(
    sc: &Scenario,
    theme: CatTheme,
    catalog: &Arc<BehaviorCatalog>,
    snapshot: Snapshot,
) -> Vec<Frame> {
    run_scenario_with(sc, theme, catalog, snapshot, OPTIONS)
}

/// [`run_scenario`], drawn with `options`.
pub fn run_scenario_with(
    sc: &Scenario,
    theme: CatTheme,
    catalog: &Arc<BehaviorCatalog>,
    snapshot: Snapshot,
    options: RenderOptions,
) -> Vec<Frame> {
    capture_scenario(sc, theme, catalog, snapshot, options, SnapView::snapshot)
}

/// [`run_scenario_with`], each frame taken from the view by `capture` (a snapshot, an op
/// stream, the display list) where catsnap snapshots it.
pub fn capture_scenario<T>(
    sc: &Scenario,
    theme: CatTheme,
    catalog: &Arc<BehaviorCatalog>,
    snapshot: Snapshot,
    options: RenderOptions,
    mut capture: impl FnMut(&mut SnapView<CatSession>) -> T,
) -> Vec<T> {
    let session = CatSession::new(
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        sc.config.clone(),
        None,
        catalog.clone(),
    );
    let mut v =
        SnapView::new(session, sc.theme.unwrap_or(theme), catalog, snapshot).with_options(options);
    let events = sc.sorted_events();
    let mut next = 0;
    let mut t = 0.0;
    let mut frames = vec![];
    for &at in &sc.captures {
        while let Some(e) = events.get(next)
            && e.t <= at
        {
            v.advance(max(0.0, e.t - t), sc.fps);
            t = max(t, e.t);
            e.ev.apply(&mut v.cat);
            next += 1;
        }
        v.advance(max(0.0, at - t), sc.fps);
        t = max(t, at);
        frames.push(capture(&mut v));
    }
    frames
}

/// A preview played as Settings' stage plays it (default options), 12 frames over the part the
/// stage shows, as `Snap.runPreview` does. Also returns the player, for what it reached.
pub fn run_preview(
    player: PreviewPlayer,
    theme: CatTheme,
    catalog: &BehaviorCatalog,
    snapshot: Snapshot,
) -> (Vec<Frame>, PreviewPlayer) {
    run_preview_with(player, theme, catalog, snapshot, OPTIONS)
}

/// [`run_preview`], drawn with `options`.
pub fn run_preview_with(
    player: PreviewPlayer,
    theme: CatTheme,
    catalog: &BehaviorCatalog,
    snapshot: Snapshot,
    options: RenderOptions,
) -> (Vec<Frame>, PreviewPlayer) {
    capture_preview(
        player,
        theme,
        catalog,
        snapshot,
        options,
        SnapView::snapshot,
    )
}

/// [`run_preview_with`], each frame taken from the view by `capture` where catsnap snapshots it.
pub fn capture_preview<T>(
    player: PreviewPlayer,
    theme: CatTheme,
    catalog: &BehaviorCatalog,
    snapshot: Snapshot,
    options: RenderOptions,
    mut capture: impl FnMut(&mut SnapView<PreviewPlayer>) -> T,
) -> (Vec<T>, PreviewPlayer) {
    let mut v = SnapView::new(player, theme, catalog, snapshot).with_options(options);
    // `player.start()`.
    if let Some(frame) = v.cat.skip() {
        v.draw(&frame);
    }
    let (skip, length) = (v.cat.preview().skip, v.cat.preview().length);
    let mut frames = vec![];
    for i in 0..12 {
        let target = skip + length * f64::from(i) / 11.0;
        let d = target - v.cat.scene_time();
        if d > 0.0 {
            v.advance(d, 30.0);
        }
        frames.push(capture(&mut v));
    }
    (frames, v.cat)
}

/// The player of preview `<module>.<id>` (`preview:` taken off), as Settings' stage makes it:
/// default options, an ANSI keyboard.
pub fn preview_player(
    name: &str,
    catalog: &Arc<BehaviorCatalog>,
) -> Result<PreviewPlayer, SnapError> {
    let unknown = || SnapError::Unknown(format!("Unknown preview {name}"));
    let (module_name, id) = name.split_once('.').ok_or_else(unknown)?;
    let module = catalog
        .modules()
        .iter()
        .find(|m| m.id().name() == module_name)
        .ok_or_else(unknown)?;
    let preview = module
        .previews()
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(unknown)?;
    Ok(PreviewPlayer::new(
        preview,
        module.id(),
        ModuleSettings::new(),
        KeyboardGeometry::make(PhysicalLayout::Ansi),
        catalog.clone(),
    ))
}

/// `--theme fur:eyes:accessory:keyboard`, each part falling back to the default look's.
/// Swift's `split(separator:)` drops empty parts, so `ink::scarf` reads the eyes as `scarf`.
pub fn parse_theme(v: &str) -> CatTheme {
    let p: Vec<&str> = v.split(':').filter(|s| !s.is_empty()).collect();
    CatTheme {
        fur: p
            .first()
            .and_then(|s| FurColor::from_raw_value(s))
            .unwrap_or(FurColor::Ink),
        eyes: p
            .get(1)
            .and_then(|s| EyeColor::from_raw_value(s))
            .unwrap_or(EyeColor::Gold),
        accessory: p
            .get(2)
            .and_then(|s| Accessory::from_raw_value(s))
            .unwrap_or(Accessory::None),
        keyboard: p
            .get(3)
            .and_then(|s| KeyboardFinish::from_raw_value(s))
            .unwrap_or(KeyboardFinish::SpaceGray),
        increase_contrast: false,
    }
}

/// Why a run stopped.
#[derive(Debug)]
pub enum SnapError {
    /// Not a scene catav-snap renders (catsnap exits 2).
    Unknown(String),
    /// Bad arguments.
    Usage(String),
    /// Writing the frames failed.
    Io(String),
}

impl SnapError {
    pub fn exit_code(&self) -> i32 {
        match self {
            SnapError::Unknown(_) | SnapError::Usage(_) => 2,
            SnapError::Io(_) => 1,
        }
    }
}

impl std::fmt::Display for SnapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SnapError::Unknown(m) | SnapError::Usage(m) | SnapError::Io(m) => f.write_str(m),
        }
    }
}

/// The command line: catsnap's flags (`--scenario`, `--out`, `--size`, `--theme`; others are
/// ignored, as catsnap ignores what it doesn't know), `--ops`, `--list` and `--list-gallery`.
pub struct Snap {
    pub scenario: String,
    pub out: PathBuf,
    /// Where to write the frames as op streams instead of writing PNGs into `out`.
    pub ops: Option<PathBuf>,
    pub size: f64,
    pub theme: CatTheme,
    /// Print every scene instead of rendering one.
    pub list: bool,
    /// Print catsnap's gallery looks (`--theme` arguments) instead of rendering.
    pub list_gallery: bool,
}

impl Snap {
    /// `Snap(args:)`; `args[0]` is the program.
    pub fn new(args: &[String]) -> Snap {
        let mut s = Snap {
            scenario: "typing".to_string(),
            out: PathBuf::from("build/snaps"),
            ops: None,
            size: 360.0,
            theme: CatTheme::INK,
            list: false,
            list_gallery: false,
        };
        let mut i = 1;
        while i < args.len() {
            let v = args.get(i + 1).map_or("", String::as_str);
            match args[i].as_str() {
                "--scenario" => {
                    s.scenario = v.to_string();
                    i += 1;
                }
                "--out" => {
                    s.out = PathBuf::from(v);
                    i += 1;
                }
                "--ops" => {
                    s.ops = Some(PathBuf::from(v));
                    i += 1;
                }
                "--size" => {
                    s.size = v.parse().unwrap_or(360.0);
                    i += 1;
                }
                "--theme" => {
                    s.theme = parse_theme(v);
                    i += 1;
                }
                "--list" => s.list = true,
                "--list-gallery" => s.list_gallery = true,
                _ => {}
            }
            i += 1;
        }
        s
    }

    pub fn run(&self) -> Result<(), SnapError> {
        let catalog = BehaviorCatalog::standard();
        if self.list {
            for name in scenarios::list(&catalog) {
                println!("{name}");
            }
            return Ok(());
        }
        if self.list_gallery {
            for (_, theme) in scenarios::gallery_themes() {
                println!("{}", scenarios::theme_arg(&theme));
            }
            return Ok(());
        }
        if self.scenario == "gallery" || self.scenario == "icon" {
            return Err(SnapError::Unknown(format!(
                "{} isn't ported (it renders no frames to compare)",
                self.scenario
            )));
        }
        let snapshot = Snapshot::new(self.size)
            .ok_or_else(|| SnapError::Usage(format!("size {} draws no pixels", self.size)))?;
        let dir = self.ops.as_ref().unwrap_or(&self.out);
        std::fs::create_dir_all(dir)
            .map_err(|e| SnapError::Io(format!("{}: {e}", dir.display())))?;
        if let Some(name) = self.scenario.strip_prefix("preview:") {
            return self.run_preview(name, &catalog, snapshot);
        }
        let Some(sc) = scenarios::named(&self.scenario, &catalog) else {
            return Err(SnapError::Unknown(format!(
                "Unknown scenario {}",
                self.scenario
            )));
        };
        let file = safe(&self.scenario);
        match &self.ops {
            Some(dir) => {
                let frames =
                    capture_scenario(&sc, self.theme, &catalog, snapshot, OPTIONS, SnapView::ops);
                write_ops(dir, &file, &frames, snapshot)
            }
            None => self.write(&file, &run_scenario(&sc, self.theme, &catalog, snapshot)),
        }
    }

    fn run_preview(
        &self,
        name: &str,
        catalog: &Arc<BehaviorCatalog>,
        snapshot: Snapshot,
    ) -> Result<(), SnapError> {
        let player = preview_player(name, catalog)?;
        let file = safe(&format!("preview-{name}"));
        let player = match &self.ops {
            Some(dir) => {
                let (frames, player) = capture_preview(
                    player,
                    self.theme,
                    catalog,
                    snapshot,
                    OPTIONS,
                    SnapView::ops,
                );
                write_ops(dir, &file, &frames, snapshot)?;
                player
            }
            None => {
                let (frames, player) = run_preview(player, self.theme, catalog, snapshot);
                self.write(&file, &frames)?;
                player
            }
        };
        let shows: Vec<String> = player
            .preview()
            .shows
            .iter()
            .map(|s| s.to_string())
            .collect();
        println!(
            "{name}: reached {} of {} ({})",
            player.reached(),
            shows.len(),
            shows.join(", ")
        );
        Ok(())
    }

    /// `<out>/<file>-NN.png` and `<out>/<file>-NN.text.json`, NN from 01.
    fn write(&self, file: &str, frames: &[Frame]) -> Result<(), SnapError> {
        for (i, f) in frames.iter().enumerate() {
            let stem = self.out.join(format!("{file}-{:02}", i + 1));
            let png = path_with(&stem, "png");
            f.image
                .save_png(&png)
                .map_err(|e| SnapError::Io(format!("{}: {e}", png.display())))?;
            let json = path_with(&stem, "text.json");
            let sidecar = compare::Sidecar {
                text_rects: f.text_rects.clone(),
                props: Some(f.props.clone()),
                view: None,
            };
            compare::write_sidecar(&json, &sidecar)
                .map_err(|e| SnapError::Io(format!("{}: {e}", json.display())))?;
        }
        println!(
            "wrote {}/{file}-NN.png ({} frames)",
            self.out.display(),
            frames.len()
        );
        Ok(())
    }
}

/// `<dir>/<file>-NN.ops` and `<dir>/<file>-NN.text.json`, NN from 01: each frame's stream, and
/// the sidecar `compare` reads with the view to draw the stream at.
fn write_ops(
    dir: &Path,
    file: &str,
    frames: &[OpsFrame],
    snapshot: Snapshot,
) -> Result<(), SnapError> {
    let view = [
        snapshot.bounds.width(),
        snapshot.bounds.height(),
        Snapshot::SCALE,
    ];
    for (i, f) in frames.iter().enumerate() {
        let stem = dir.join(format!("{file}-{:02}", i + 1));
        let ops = path_with(&stem, "ops");
        std::fs::write(&ops, &f.stream)
            .map_err(|e| SnapError::Io(format!("{}: {e}", ops.display())))?;
        let json = path_with(&stem, "text.json");
        let sidecar = compare::Sidecar {
            text_rects: f.text_rects.clone(),
            props: Some(f.props.clone()),
            view: Some(view),
        };
        compare::write_sidecar(&json, &sidecar)
            .map_err(|e| SnapError::Io(format!("{}: {e}", json.display())))?;
    }
    println!(
        "wrote {}/{file}-NN.ops ({} frames)",
        dir.display(),
        frames.len()
    );
    Ok(())
}

/// `stem` with `.ext` appended (scene names hold dots, so `with_extension` would cut them).
fn path_with(stem: &Path, ext: &str) -> PathBuf {
    let mut s = stem.as_os_str().to_owned();
    s.push(".");
    s.push(ext);
    PathBuf::from(s)
}

/// File names: `:` becomes `-`.
pub fn safe(s: &str) -> String {
    s.replace(':', "-")
}

#[cfg(test)]
mod tests {
    use super::*;
    use catav_core::behavior::behavior_preview::BehaviorPreview;

    fn session() -> CatSession {
        CatSession::new(
            KeyboardGeometry::make(PhysicalLayout::Ansi),
            Default::default(),
            None,
            BehaviorCatalog::standard(),
        )
    }

    fn view<C: Stepper>(cat: C) -> SnapView<C> {
        SnapView::new(
            cat,
            CatTheme::INK,
            &BehaviorCatalog::standard(),
            Snapshot::new(140.0).unwrap(),
        )
    }

    /// The view's advance is `CatSession::advance`, step for step, with every step drawn.
    #[test]
    fn advance_steps_like_the_session_and_draws_every_step() {
        let mut reference = session();
        let expected = reference.advance(1.234, 30.0);
        let mut v = view(session());
        v.advance(1.234, 30.0);
        assert_eq!(v.drawn(), expected.len());
        assert_eq!(v.cat.now().to_bits(), reference.now().to_bits());
        let mut again = view(session());
        let mut frames = vec![];
        let dt = 1.0 / 30.0;
        let mut remaining: f64 = 1.234;
        while remaining > 1e-9 {
            let d = min(dt, remaining);
            frames.push(again.cat.step(d));
            remaining -= d;
        }
        assert_eq!(frames.len(), expected.len());
        assert_eq!(frames.last().unwrap().pose, expected.last().unwrap().pose);
        // No time passes, nothing is drawn.
        v.advance(0.0, 30.0);
        v.advance(1e-10, 30.0);
        assert_eq!(v.drawn(), expected.len());
    }

    fn preview(module: &str, id: &str) -> (BehaviorPreview, PreviewPlayer) {
        let catalog = BehaviorCatalog::standard();
        let m = catalog
            .modules()
            .iter()
            .find(|m| m.id().name() == module)
            .unwrap()
            .clone();
        let p = m.previews().into_iter().find(|p| p.id == id).unwrap();
        let player = PreviewPlayer::new(
            p.clone(),
            m.id(),
            ModuleSettings::new(),
            KeyboardGeometry::make(PhysicalLayout::Ansi),
            catalog,
        );
        (p, player)
    }

    /// The skip draws once (its last step); then each frame's advance draws every step, and a
    /// frame already reached draws nothing.
    #[test]
    fn previews_draw_the_skips_last_step_then_every_step() {
        let catalog = BehaviorCatalog::standard();
        let snapshot = Snapshot::new(140.0).unwrap();
        let (p, player) = preview("welcomeBack", "back");
        assert!(p.skip > 0.0);
        let mut v = SnapView::new(player, CatTheme::INK, &catalog, snapshot);
        if let Some(frame) = v.cat.skip() {
            v.draw(&frame);
        }
        assert_eq!(v.drawn(), 1);
        assert_eq!(v.cat.scene_time(), p.skip);

        let (p, player) = preview("idleLife", "earTwitch");
        assert_eq!(p.skip, 0.0);
        let (frames, player) = run_preview(player, CatTheme::INK, &catalog, snapshot);
        assert_eq!(frames.len(), 12);
        assert!((player.scene_time() - p.length).abs() < 1e-9);
    }

    #[test]
    fn themes_parse_like_catsnap() {
        assert_eq!(parse_theme("ink:gold:none:spaceGray"), CatTheme::INK);
        let t = parse_theme("ginger:green:bowTie:silver");
        assert_eq!(
            (t.fur, t.eyes, t.accessory, t.keyboard),
            (
                FurColor::Ginger,
                EyeColor::Green,
                Accessory::BowTie,
                KeyboardFinish::Silver
            )
        );
        // Unknown parts fall back; empty parts are dropped, not skipped over.
        let t = parse_theme("calico::scarf");
        assert_eq!(
            (t.fur, t.eyes, t.accessory),
            (FurColor::Calico, EyeColor::Gold, Accessory::None)
        );
        assert_eq!(parse_theme(""), CatTheme::INK);
    }

    #[test]
    fn args_parse_like_catsnap() {
        let args = |s: &str| -> Vec<String> {
            std::iter::once("catav-snap")
                .chain(s.split_whitespace())
                .map(String::from)
                .collect()
        };
        let s = Snap::new(&args(""));
        assert_eq!(
            (s.scenario.as_str(), s.size, s.list),
            ("typing", 360.0, false)
        );
        assert_eq!(s.out, PathBuf::from("build/snaps"));
        assert_eq!(s.ops, None);
        let s = Snap::new(&args(
            "--bg light --scenario preview:sleep.wake --size 140 --out x --theme snow --list",
        ));
        assert_eq!(s.scenario, "preview:sleep.wake");
        assert_eq!((s.size, s.list), (140.0, true));
        assert_eq!(s.theme.fur, FurColor::Snow);
        assert_eq!(Snap::new(&args("--size big")).size, 360.0);
        let s = Snap::new(&args("--scenario idle --ops o --size 140"));
        assert_eq!(
            (s.scenario.as_str(), s.ops, s.size),
            ("idle", Some(PathBuf::from("o")), 140.0)
        );
    }

    #[test]
    fn file_names_keep_dots() {
        assert_eq!(safe("action:wave"), "action-wave");
        assert_eq!(
            path_with(Path::new("out/preview-sleep.wake-01"), "text.json"),
            PathBuf::from("out/preview-sleep.wake-01.text.json")
        );
    }
}
