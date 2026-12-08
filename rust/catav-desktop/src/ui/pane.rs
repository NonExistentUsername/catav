//! A cat drawn into a rectangle of a window ([`CatPane`]): a ▶ behaviour preview (the Mac's
//! `BehaviorPreviewStage`, a `CatDriver` over `Source::Preview`) or the Cat tab's demo cat typing
//! "hello there" (the Mac's `CatPreview`), on the Mac's soft stage (`PreviewStage`: a rounded
//! gradient that keeps a black cat readable in light and dark).
//!
//! Its frames don't go through egui (the previews' two CPU cuts): the pane steps on
//! its own clock at the desktop pacer's rates, redraws only the cat's damage
//! (`render_region`, as the cat's window does), composes that over the stage, and says which
//! window pixels changed; the painter copies just those into the window's frame
//! ([`raster::blit`]) and presents just them. egui only leaves the pane its rectangle
//! ([`CatPane::place`]).
//!
//! [`portrait`]: a still of the cat's head in a look, for the Cat tab's accessory tiles (the
//! Mac's `CatView.portrait`, map G8).

use super::raster::{self, Frame};
use crate::keys::Labels;
use catav_core::behavior::activity::Activity;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::senses::stimulus::ActivityRequested;
use catav_core::behavior::settings_storage::MemoryStorage;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::modules::sleep::sleep_module::SleepModule;
use catav_draw::raster::{Cache, Damage, Fonts, PixelRect, render, render_region};
use catav_draw::theme::CatTheme;
use catav_shell::app::Desktop;
use catav_shell::demo::DemoTyper;
use catav_shell::driver::{CatDriver, FrameOut, Pointer, Source};
use catav_shell::pacer::{FramePacer, Policy};
use catav_shell::prefs::AppPrefs;
use catav_shell::preview::PreviewDriver;
use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, PathBuilder, Pixmap, Point, SpreadMode,
    Stroke, Transform,
};

/// What the Cat tab's demo cat types, on a loop (the Mac's `CatPreview`).
pub const DEMO_TEXT: &str = "hello there";
/// The demo cat doesn't nap while the person picks a colour: it falls asleep after 15 minutes.
pub const DEMO_SLEEP_DELAY: f64 = 15.0 * 60.0;
/// The seed of the demo cat and of the portraits: the seed a manual cat view had in 1.0.0.
pub const SEED: u64 = 42;
/// The stage's corner radius, in points (the Mac's 16 at its 320 pt stage; a little less here).
const CORNER: f32 = 12.0;

/// The fonts the cat's text draws with (the Zzz, the pop-ups).
pub type CatFonts = Option<Arc<dyn Fonts + Send + Sync>>;

thread_local! {
    /// Live panes on this thread (the loop's).
    static ALIVE: Cell<usize> = const { Cell::new(0) };
}

/// How many panes are alive on this thread: none once their window has closed.
pub fn alive() -> usize {
    ALIVE.with(Cell::get)
}

/// What's behind the stage and how it looks: the window's fill around its rounded corners, and
/// light or dark.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Look {
    pub dark: bool,
    pub behind: egui::Color32,
}

/// Where the pane is in its window, in pixels, as the last layout placed it.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Place {
    /// The stage's top-left corner and size.
    origin: (i32, i32),
    size: (u32, u32),
    /// The part of it the window shows (a scroll area may hide the rest); `None`: none.
    visible: Option<PixelRect>,
    ppp: f32,
    look: Look,
}

/// A cat in a rectangle of a window, stepped and drawn on its own clock.
pub struct CatPane {
    driver: CatDriver,
    demo: Option<DemoTyper>,
    pacer: FramePacer,
    cache: Cache,
    /// The cat's width, in points.
    width: f64,
    place: Option<Place>,
    /// The cat's pixels (transparent around it), the stage, and the two composed: what goes into
    /// the window. Made at the first layout and again when the scale, size or look change.
    cat: Option<Pixmap>,
    stage: Option<Pixmap>,
    pixels: Option<Pixmap>,
    /// The pane's clock starts at its first step.
    start: Option<Instant>,
    /// `None`: due at once (not stepped yet, or made anew).
    next_frame: Option<Instant>,
    /// The keycap labels it was last given.
    labels: Option<Labels>,
    /// Since when its clock is held ([`CatPane::hold`]).
    held: Option<Instant>,
}

impl CatPane {
    /// The scene `scene` of `module` playing on a cat `width` points wide, with the person's
    /// `options` (the sandbox's way, `PreviewDriver`), `theme`, keyboard `layout` and `fonts`;
    /// `None` for a feature this computer can't serve or a scene it doesn't have. Its first
    /// seconds (the scene's skip) are run at once.
    #[allow(clippy::too_many_arguments)]
    pub fn preview(
        desktop: &Desktop,
        module: ModuleID,
        scene: &str,
        options: ModuleSettings,
        theme: CatTheme,
        layout: PhysicalLayout,
        fonts: CatFonts,
        width: f64,
    ) -> Option<CatPane> {
        let preview = PreviewDriver::new(
            module.name(),
            scene,
            options,
            KeyboardGeometry::make(layout),
            desktop.catalog().clone(),
        )?;
        let mut driver = CatDriver::new(
            Source::Preview(preview),
            theme,
            Desktop::RENDER_OPTIONS,
            fonts,
        );
        driver.start();
        Some(CatPane::with(driver, None, width))
    }

    /// The Cat tab's cat, `width` points wide, typing [`DEMO_TEXT`] on a loop in the person's
    /// look and with their pop-ups switch (`prefs`), on the default settings (falling asleep
    /// only after [`DEMO_SLEEP_DELAY`]).
    pub fn demo(
        desktop: &Desktop,
        prefs: &AppPrefs,
        layout: PhysicalLayout,
        fonts: CatFonts,
        width: f64,
    ) -> CatPane {
        CatPane::typing(desktop, prefs, layout, fonts, width, DEMO_TEXT)
    }

    /// A demo cat typing `text` on a loop (the first-run window's "hi"): [`CatPane::demo`]'s
    /// cat with another text.
    pub fn typing(
        desktop: &Desktop,
        prefs: &AppPrefs,
        layout: PhysicalLayout,
        fonts: CatFonts,
        width: f64,
        text: &str,
    ) -> CatPane {
        let driver = CatPane::live_driver(desktop, prefs, layout, fonts);
        let mut demo = DemoTyper::new(SEED);
        demo.set_text(Some(text), 0.0);
        CatPane::with(driver, Some(demo), width)
    }

    /// A cat that waves once as it appears (the Mac's `CatPreview(activity: .wave)`, the
    /// first-run window's hello), then goes on as a cat does.
    pub fn wave(
        desktop: &Desktop,
        prefs: &AppPrefs,
        layout: PhysicalLayout,
        fonts: CatFonts,
        width: f64,
    ) -> CatPane {
        let mut driver = CatPane::live_driver(desktop, prefs, layout, fonts);
        driver.receive(
            &ActivityRequested {
                activity: Activity::wave(),
            },
            0.0,
        );
        CatPane::with(driver, None, width)
    }

    /// The person's cat, as a pane shows it: their look and pop-ups switch on the default
    /// settings, falling asleep only after [`DEMO_SLEEP_DELAY`].
    fn live_driver(
        desktop: &Desktop,
        prefs: &AppPrefs,
        layout: PhysicalLayout,
        fonts: CatFonts,
    ) -> CatDriver {
        let mut modules = desktop.load_settings(&MemoryStorage::new());
        modules.set(SleepModule::FALL_ASLEEP_AFTER, DEMO_SLEEP_DELAY);
        // Typing along paused stops the person's cat, not this one.
        let prefs = AppPrefs {
            mirroring_paused: false,
            ..*prefs
        };
        desktop.driver(&prefs, modules, layout, SEED, fonts)
    }

    /// The cat's width in points, from the next layout on: the pane is made anew then.
    pub fn set_width(&mut self, width: f64) {
        if self.width != width {
            self.width = width;
            self.place = None;
        }
    }

    fn with(driver: CatDriver, demo: Option<DemoTyper>, width: f64) -> CatPane {
        ALIVE.with(|n| n.set(n.get() + 1));
        CatPane {
            driver,
            demo,
            pacer: FramePacer::new(Policy::Desktop),
            cache: Cache::new(),
            width,
            place: None,
            cat: None,
            stage: None,
            pixels: None,
            start: None,
            next_frame: None,
            labels: None,
            held: None,
        }
    }

    /// The cat's height in points for its width (the canvas's proportion, 200 × 172).
    pub fn height_for(width: f64) -> f64 {
        width * 172.0 / 200.0
    }

    /// Takes a rectangle of `ui` `height` points tall, as wide as it is, for the stage, behind
    /// which the window shows `behind`: the cat is centred in it. Called at each layout; a
    /// change of scale, size or look makes the pixels anew and the next frame due at once.
    pub fn place(
        &mut self,
        ui: &mut egui::Ui,
        height: f32,
        behind: egui::Color32,
    ) -> egui::Response {
        let (rect, response) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), height),
            egui::Sense::hover(),
        );
        let ppp = ui.ctx().pixels_per_point();
        let px = |v: f32| (v * ppp).round() as i32;
        let origin = (px(rect.min.x), px(rect.min.y));
        let size = (
            (px(rect.max.x) - origin.0).max(1) as u32,
            (px(rect.max.y) - origin.1).max(1) as u32,
        );
        let clip = ui.clip_rect();
        let visible = PixelRect::new(
            origin.0,
            origin.1,
            origin.0 + size.0 as i32,
            origin.1 + size.1 as i32,
        )
        .clip(
            px(clip.min.x),
            px(clip.min.y),
            px(clip.max.x),
            px(clip.max.y),
        );
        let look = Look {
            dark: ui.visuals().dark_mode,
            behind,
        };
        let place = Place {
            origin,
            size,
            visible,
            ppp,
            look,
        };
        let remake = self
            .place
            .is_none_or(|p| (p.size, p.ppp, p.look) != (size, ppp, look));
        self.place = Some(place);
        if remake {
            self.remake(place);
        }
        response
    }

    /// The pixels for `place`: the cat at its scale, the stage at its size and look.
    fn remake(&mut self, place: Place) {
        let ppp = f64::from(place.ppp);
        if !self.driver.set_width(self.width, ppp) {
            self.cat = None;
            return;
        }
        self.driver.invalidate();
        self.cat = self
            .driver
            .viewport()
            .and_then(|v| Pixmap::new(v.width, v.height));
        self.stage = stage(place.size, place.ppp, place.look, CORNER);
        self.pixels = self.stage.clone();
        self.next_frame = None;
    }

    /// The cat's top-left corner within the stage, in pixels: centred.
    fn cat_offset(&self) -> Option<(i32, i32)> {
        let (place, cat) = (self.place?, self.cat.as_ref()?);
        Some((
            (place.size.0 as i32 - cat.width() as i32) / 2,
            (place.size.1 as i32 - cat.height() as i32) / 2,
        ))
    }

    /// The part of the window the pane shows, in pixels; `None` before its first layout, or
    /// when scrolled out of sight.
    pub fn rect(&self) -> Option<PixelRect> {
        self.place?.visible
    }

    /// When its next frame is due; `None` when it is due at once (not stepped since it was
    /// made or placed anew).
    pub fn next_frame(&self) -> Option<Instant> {
        self.next_frame
    }

    /// Whether a frame is due at `now`.
    pub fn is_due(&self, now: Instant) -> bool {
        self.next_frame.is_none_or(|at| at <= now)
    }

    /// Holds its clock from `now` on (its window unfocused or covered): a frame stepped while
    /// held shows that moment.
    pub fn hold(&mut self, now: Instant) {
        self.held.get_or_insert(now);
    }

    /// Its clock goes on at `now` from where it was held (the cat as it was, a scene where it
    /// stopped, the demo's next key not all at once), its next frame due at once.
    pub fn resume(&mut self, now: Instant) {
        let Some(at) = self.held.take() else {
            return;
        };
        if let Some(start) = &mut self.start {
            *start += now.saturating_duration_since(at);
        }
        self.next_frame = None;
    }

    /// One frame at `now`, on the pane's clock (from its first step, less the time it was held;
    /// while held, the moment it was held), at the desktop pacer's rate for the cat's mode: the
    /// demo's keys due, the cat's step, its damage redrawn and composed over the stage. The
    /// window pixels that changed, if any of them shows.
    pub fn step(&mut self, now: Instant) -> Option<PixelRect> {
        let start = *self.start.get_or_insert(now);
        let t = self
            .held
            .unwrap_or(now)
            .saturating_duration_since(start)
            .as_secs_f64();
        if let Some(demo) = &mut self.demo
            && demo.press_due(t, &mut self.driver) > 0
        {
            self.pacer.on_key();
        }
        let step = self.driver.step(t, Pointer::Untracked);
        self.pacer.on_frame(step.info.frame_rate);
        let period = Duration::from_secs_f64(1.0 / f64::from(self.pacer.fps()));
        let next = self.next_frame.map_or(now + period, |at| at + period);
        // Late (the loop was busy): no burst of frames to catch up.
        self.next_frame = Some(if next <= now { now + period } else { next });
        let FrameOut::Damage(damage) = step.out else {
            return None;
        };
        let offset = self.cat_offset()?;
        let place = self.place?;
        let (Some(cat), Some(stage), Some(pixels)) = (&mut self.cat, &self.stage, &mut self.pixels)
        else {
            return None;
        };
        let base = self.driver.viewport().map(|v| v.base)?;
        render_region(
            self.driver.display_list(),
            cat,
            base,
            self.driver.fonts(),
            &mut self.cache,
            &damage,
        );
        let whole = PixelRect::new(0, 0, cat.width() as i32, cat.height() as i32);
        let changed = match &damage {
            Damage::Empty => return None,
            Damage::Full => whole,
            Damage::Rects(rects) => rects
                .iter()
                .filter_map(|r| r.clip(whole.x0, whole.y0, whole.x1, whole.y1))
                .reduce(PixelRect::union)?,
        };
        compose(pixels, stage, cat, offset, changed);
        let (x, y) = (place.origin.0 + offset.0, place.origin.1 + offset.1);
        let visible = place.visible?;
        PixelRect::new(
            changed.x0 + x,
            changed.y0 + y,
            changed.x1 + x,
            changed.y1 + y,
        )
        .clip(visible.x0, visible.y0, visible.x1, visible.y1)
    }

    /// Copies the pane's pixels into `frame`: those `within` (a step's damage), or all it shows.
    pub fn draw(&self, frame: &mut Frame, within: Option<PixelRect>) {
        let (Some(place), Some(pixels)) = (self.place, &self.pixels) else {
            return;
        };
        if let Some(rect) = within.or(place.visible) {
            raster::blit(frame, place.origin, pixels, rect);
        }
    }

    /// The person's look: the cat drawn whole in it at the next frame, due at once.
    pub fn set_theme(&mut self, theme: CatTheme) {
        self.driver.set_theme(theme);
        self.driver.invalidate();
        self.next_frame = None;
    }

    /// The keycap labels in the person's layout: taken if they are not the ones it has (the same
    /// `Arc` is a pointer comparison), and drawn whole at the next frame. Empty labels (none made
    /// yet) change nothing.
    pub fn give_labels(&mut self, labels: &Labels) {
        let same = match &self.labels {
            Some(have) => Arc::ptr_eq(have, labels) || **have == **labels,
            None => labels.is_empty(),
        };
        if same {
            return;
        }
        self.labels = Some(labels.clone());
        self.driver.set_labels((**labels).clone());
        self.driver.invalidate();
        self.next_frame = None;
    }

    /// The person's pop-ups switch (the demo cat's).
    pub fn set_show_popups(&mut self, on: bool) {
        self.driver.set_show_popups(on);
    }

    /// The person's options changed: a preview's cat takes them at once, its scene going on.
    pub fn set_options(&mut self, options: ModuleSettings) {
        if let Some(preview) = self.driver.preview_mut() {
            preview.set_options(options);
        }
    }
}

impl Drop for CatPane {
    fn drop(&mut self) {
        ALIVE.with(|n| n.set(n.get() - 1));
    }
}

/// The cat's pixels over the stage's, into `out`, in `rect` of the cat (whose top-left corner is
/// at `at` in the stage): premultiplied source-over.
fn compose(out: &mut Pixmap, stage: &Pixmap, cat: &Pixmap, at: (i32, i32), rect: PixelRect) {
    let (ow, oh) = (out.width() as i32, out.height() as i32);
    let Some(r) = PixelRect::new(
        rect.x0 + at.0,
        rect.y0 + at.1,
        rect.x1 + at.0,
        rect.y1 + at.1,
    )
    .clip(0, 0, ow, oh) else {
        return;
    };
    let cw = cat.width() as usize;
    let (src, back) = (cat.data(), stage.data());
    let dst = out.data_mut();
    for y in r.y0..r.y1 {
        for x in r.x0..r.x1 {
            let o = (y as usize * ow as usize + x as usize) * 4;
            let c = ((y - at.1) as usize * cw + (x - at.0) as usize) * 4;
            let k = 255 - u32::from(src[c + 3]);
            for i in 0..4 {
                let b = u32::from(back[o + i]) * k;
                dst[o + i] = src[c + i].saturating_add(((b + 127) / 255) as u8);
            }
        }
    }
}

/// `picture` (a portrait) centred on a stage of its size with corners of `corner` points (the
/// Mac's accessory tiles).
pub fn on_stage(picture: &Pixmap, ppp: f32, look: Look, corner: f32) -> Option<Pixmap> {
    let (w, h) = (picture.width(), picture.height());
    let mut out = stage((w, h), ppp, look, corner)?;
    let back = out.clone();
    let whole = PixelRect::new(0, 0, w as i32, h as i32);
    compose(&mut out, &back, picture, (0, 0), whole);
    Some(out)
}

/// The stage, `size` pixels at `ppp`: the window's fill, then a rounded rectangle (`corner`
/// points) in the Mac's soft gradient (top-left to bottom-right) with a hairline edge.
fn stage(size: (u32, u32), ppp: f32, look: Look, corner: f32) -> Option<Pixmap> {
    let mut pixmap = Pixmap::new(size.0, size.1)?;
    let [r, g, b, a] = look.behind.to_array();
    pixmap.fill(Color::from_rgba8(r, g, b, a));
    let (w, h) = (size.0 as f32, size.1 as f32);
    let edge = 0.5 * ppp;
    let path = rounded(edge / 2.0, edge / 2.0, w - edge, h - edge, corner * ppp)?;
    let (from, to) = if look.dark {
        ((0.20, 0.22, 0.33), (0.29, 0.22, 0.33))
    } else {
        ((0.84, 0.88, 0.98), (0.96, 0.88, 0.90))
    };
    let rgb = |(r, g, b): (f32, f32, f32)| Color::from_rgba(r, g, b, 1.0).unwrap_or(Color::WHITE);
    let shader = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(w, h),
        vec![
            GradientStop::new(0.0, rgb(from)),
            GradientStop::new(1.0, rgb(to)),
        ],
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    let mut paint = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    pixmap.fill_path(
        &path,
        &paint,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
    let line = if look.dark {
        Color::from_rgba8(255, 255, 255, 31)
    } else {
        Color::from_rgba8(0, 0, 0, 26)
    };
    paint.set_color(line);
    let stroke = Stroke {
        width: edge,
        ..Stroke::default()
    };
    pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    Some(pixmap)
}

/// A rounded rectangle's outline (circular corners of radius `r`, as cubic Béziers).
fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = if r > w / 2.0 { w / 2.0 } else { r };
    let r = if r > h / 2.0 { h / 2.0 } else { r };
    // The control points' distance for a quarter circle.
    let k = r * 0.552_284_8;
    let (x1, y1) = (x + w, y + h);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x1 - r, y);
    pb.cubic_to(x1 - r + k, y, x1, y + r - k, x1, y + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x + r, y1);
    pb.cubic_to(x + r - k, y1, x, y1 - r + k, x, y1 - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

/// A still of the head and shoulders of a cat in `theme`, `px` pixels square (the Mac's
/// `CatView.portrait`): a cat seeded [`SEED`], 0.6 s in at 30 fps, drawn at 200 points wide and
/// cropped to the canvas's (56, 12, 88, 88). `None` if the cat can't be drawn at that size.
pub fn portrait(desktop: &Desktop, theme: CatTheme, px: u32, fonts: CatFonts) -> Option<Pixmap> {
    let modules = desktop.load_settings(&MemoryStorage::new());
    let mut prefs = AppPrefs::desktop();
    prefs.theme = theme;
    let mut driver = desktop.driver(&prefs, modules, PhysicalLayout::PcAnsi, SEED, fonts);
    let scale = f64::from(px) / 88.0;
    if !driver.set_width(200.0, scale) {
        return None;
    }
    driver.advance(0.6, 30.0);
    let mut pixmap = Pixmap::new(px, px)?;
    let s = scale as f32;
    let base = Transform::from_row(s, 0.0, 0.0, s, -56.0 * s, -12.0 * s);
    render(
        driver.display_list(),
        &mut pixmap,
        base,
        driver.fonts(),
        &mut Cache::new(),
    );
    Some(pixmap)
}
