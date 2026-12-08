//! The live driver (moved from `catav-ffi`'s `cat.rs`, with `CatView`'s pause rule): a
//! `CatSession` stepped on the shell's clock, or a Settings preview, and the `Renderer` drawing
//! each step.
//!
//! The stepping contract: each displayed frame is one [`CatDriver::step`] (the clock, the
//! pointer, one session step, then `Renderer::apply` with the options the driver was made with),
//! with nothing in between. Inputs between frames are stamped at the shell's time
//! (`CatSession::set_now`). A preview's scene keeps a clock of its own, moved on by the shell's
//! at each step, and its cat senses only the scene's steps, so the live inputs (keys, stimuli,
//! the pointer, bedtime, the grab) and a config are ignored or refused on it.
//!
//! What draws the display list is the shell's: the Mac diffs it into layer ops (`catav-ffi`,
//! `core_animation: true`), the desktop rasterizes it (`core_animation: false`). For a
//! rasterizing shell each step also says what changed ([`FrameOut`]): the window keeps the last
//! frame in its buffer, redraws only the damage (`raster::render_region`, at the driver's
//! [`Viewport`], with the driver's [`fonts`](CatDriver::fonts)) and presents only that, and a
//! frame that draws as the last did is neither drawn nor presented.

use crate::bounds::{MAX_ADVANCE_STEPS, MAX_POINTER, scale_ok, time_ok, width_ok};
use crate::preview::PreviewDriver;
use catav_core::behavior::cat_brain::BrainConfig;
use catav_core::behavior::modes::strategies::FrameRatePreference;
use catav_core::behavior::senses::stimulus::Stimulus;
use catav_core::cat::CatFrame;
use catav_core::geom::{Point, Rect};
use catav_core::input::key_event::KeyEvent;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_core::layout::CatLayout;
use catav_core::math::min;
use catav_core::session::CatSession;
use catav_draw::display_list::{DisplayList, Transform};
use catav_draw::fonts::NoText;
use catav_draw::raster::{Damage, DamageTracker, Fonts};
use catav_draw::renderer::{RenderOptions, Renderer};
use catav_draw::theme::CatTheme;
use std::collections::BTreeMap;
use std::sync::Arc;

/// Where the pointer is at a step, in canvas units (y down).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pointer {
    /// Not tracked (a preview, or the shell doesn't follow it): nothing is sent.
    Untracked,
    /// Away from the cat's window.
    Away,
    /// At this canvas point. Beyond ±[`MAX_POINTER`] or not finite, nothing is sent.
    At(Point),
}

/// After a step: the current mode's frame rate (for the shell's pacer), whether the cat purrs,
/// and the session's time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct FrameInfo {
    pub frame_rate: FrameRatePreference,
    pub purring: bool,
    pub now: f64,
}

/// What a rasterizing shell does with a frame.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum FrameOut {
    /// It draws as the last frame did: nothing to rasterize or present.
    Unchanged,
    /// Redraw this of the window's buffer, which holds the last frame
    /// (`raster::render_region`), then present it.
    Damage(Damage),
}

/// After a step: its info, and what to draw of it.
#[derive(Clone, PartialEq, Debug)]
pub struct Step {
    pub info: FrameInfo,
    pub out: FrameOut,
}

/// The pixels a rasterizing shell draws the cat into, and the canvas transform: a view `pt` points
/// wide at `scale` pixels per point is ⌊width · scale⌋ × ⌊height · scale⌋ pixels, the canvas scaled
/// to its width and bottom-aligned (the rows of a fractional height are cut at the top, as the
/// reference raster and the Mac's view cut them).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Viewport {
    pub width: u32,
    pub height: u32,
    pub base: Transform,
}

impl Viewport {
    /// `None` when the view would have no pixels or the numbers aren't ones.
    pub fn new(pt: f64, scale: f64) -> Option<Viewport> {
        let canvas = CatLayout::standard().canvas;
        let (w, h) = (pt * scale, pt * canvas.height / canvas.width * scale);
        let fits = |v: f64| v.is_finite() && (1.0..u32::MAX as f64).contains(&v);
        if !fits(w) || !fits(h) {
            return None;
        }
        let s = (scale * pt / canvas.width) as f32;
        Some(Viewport {
            width: w.floor() as u32,
            height: h.floor() as u32,
            base: Transform::from_row(s, 0.0, 0.0, s, 0.0, -(h - h.floor()) as f32),
        })
    }
}

/// Whether pausing ended a purr the last step reported: the shell stops its sound, since no
/// frame comes while paused to say so (`CatView.isPaused`).
#[must_use]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PurrEnded(pub bool);

/// What steps the cat.
pub enum Source {
    /// The person's cat, on the shell's clock.
    Live(CatSession),
    /// A Settings preview: a scene on a clock of its own, moved on by the shell's.
    Preview(PreviewDriver),
}

impl Source {
    fn session(&self) -> &CatSession {
        match self {
            Source::Live(session) => session,
            Source::Preview(preview) => preview.player().session(),
        }
    }

    fn session_mut(&mut self) -> &mut CatSession {
        match self {
            Source::Live(session) => session,
            Source::Preview(preview) => preview.player_mut().session_mut(),
        }
    }
}

/// A live cat or a preview, its renderer and the last frame's info. No `Debug`: the renderer's
/// display list holds pop-up text.
pub struct CatDriver {
    source: Source,
    renderer: Renderer,
    options: RenderOptions,
    /// What the last step returned (a refused step returns it again).
    last: FrameInfo,
    paused: bool,
    /// The purr as the shell last heard it: the last step's, false once a pause ended it.
    purring: bool,
    /// What measures and draws text: the renderer's, or none.
    fonts: Arc<dyn Fonts + Send + Sync>,
    /// The pixels at the last width and scale.
    viewport: Option<Viewport>,
    /// The last frame handed out ([`CatDriver::frame_out`]), to tell the next one's damage.
    shown: DamageTracker,
}

impl CatDriver {
    /// A driver for `source`, drawn in `theme` with `options` (the Mac's or the desktop's) and,
    /// if given, `fonts` measuring the pop-ups' text (without, the bubbles are square). The
    /// renderer takes the session's keyboard and catalog. Set its width
    /// ([`CatDriver::set_width`]) before the first step.
    pub fn new(
        source: Source,
        theme: CatTheme,
        options: RenderOptions,
        fonts: Option<Arc<dyn Fonts + Send + Sync>>,
    ) -> CatDriver {
        let session = source.session();
        let mut renderer = Renderer::new(
            theme,
            session.cat().geometry().clone(),
            session.cat().brain.catalog(),
        );
        if let Some(fonts) = &fonts {
            renderer.set_fonts(fonts.clone());
        }
        CatDriver {
            last: info(session, false),
            source,
            renderer,
            options,
            paused: false,
            purring: false,
            fonts: fonts.unwrap_or_else(|| Arc::new(NoText)),
            viewport: None,
            shown: DamageTracker::new(),
        }
    }

    // MARK: - Clock

    /// One displayed frame at `now`: the clock moves there, the pointer is sent, the session
    /// steps once and the renderer draws the step; then what changed ([`CatDriver::frame_out`]).
    /// A time that isn't finite or is beyond ±1e9 s steps nothing and returns the last info,
    /// unchanged.
    ///
    /// A preview's scene moves on by `clamp(now − last, 0, 0.1)` instead
    /// ([`PreviewDriver::step`]); its pointer isn't sent.
    pub fn step(&mut self, now: f64, pointer: Pointer) -> Step {
        if !time_ok(now) {
            return Step {
                info: self.last,
                out: FrameOut::Unchanged,
            };
        }
        let frame = match &mut self.source {
            Source::Live(session) => {
                session.set_now(now);
                match pointer {
                    Pointer::Away => session.pointer(None),
                    Pointer::At(p) if p.x.abs() <= MAX_POINTER && p.y.abs() <= MAX_POINTER => {
                        session.pointer(Some(p))
                    }
                    _ => {}
                }
                session.step_to(now)
            }
            Source::Preview(preview) => preview.step(now),
        };
        self.apply(&frame);
        Step {
            info: self.last,
            out: self.frame_out(),
        }
    }

    /// What a rasterizing shell must redraw of its window, which shows the last frame handed
    /// out (by a step or by this), to show the display list as it is now:
    /// - `Damage(Full)` for the first frame, after the width, scale or fonts changed, and after
    ///   [`invalidate`](CatDriver::invalidate);
    /// - `Unchanged` when it draws as that frame did;
    /// - else `Damage(Rects)` within the [`Viewport`].
    ///
    /// The list is then taken as shown. Steps call it; call it to draw what changed outside a
    /// step (a pause drops the pop-ups). With Core Animation (the Mac, which diffs the list into
    /// layer ops itself) nothing is tracked and it is always `Damage(Full)`.
    pub fn frame_out(&mut self) -> FrameOut {
        if self.options.core_animation {
            return FrameOut::Damage(Damage::Full);
        }
        let Some(v) = self.viewport else {
            self.shown.reset();
            return FrameOut::Damage(Damage::Full);
        };
        let list = self.renderer.display_list();
        match self
            .shown
            .next(list, (v.width, v.height), v.base, &*self.fonts)
        {
            Damage::Empty => FrameOut::Unchanged,
            d => FrameOut::Damage(d),
        }
    }

    /// The window's pixels were lost (its buffer made anew, the window shown again): the next
    /// frame is drawn whole (`FrameOut::Damage(Full)`).
    pub fn invalidate(&mut self) {
        self.shown.reset();
    }

    /// Runs a preview's skip (`PreviewPlayer.start()`): its first seconds at once, unshown, the
    /// last step drawn. Call once, before the preview is shown. A live cat: a no-op.
    pub fn start(&mut self) {
        let frame = match &mut self.source {
            Source::Live(_) => None,
            Source::Preview(preview) => preview.start(),
        };
        if let Some(frame) = frame {
            self.apply(&frame);
        }
    }

    /// `seconds` of the cat's time in steps of `1 / fps`, the last one shorter, each drawn
    /// (`advance(by:fps:)` for portraits; a preview's scene time, the shell's clock left as it
    /// is). Ignored unless both are positive and finite and it is at most 10 000 steps.
    pub fn advance(&mut self, seconds: f64, fps: f64) {
        let valid = time_ok(seconds) && fps.is_finite() && seconds > 0.0 && fps > 0.0;
        if !valid || seconds * fps > MAX_ADVANCE_STEPS {
            return;
        }
        let dt = 1.0 / fps;
        let mut remaining = seconds;
        // `CatSession::advance`'s steps, each drawn right after it is taken.
        while remaining > 1e-9 {
            let d = min(dt, remaining);
            let session = self.source.session_mut();
            let frame = session.step_to(session.now() + d);
            self.apply(&frame);
            remaining -= d;
        }
    }

    /// Draws a frame the session just stepped to, and keeps its info.
    fn apply(&mut self, frame: &CatFrame) {
        let session = self.source.session();
        self.renderer.apply(frame, session, self.options);
        self.purring = frame.output.purring;
        self.last = info(session, frame.output.purring);
    }

    // MARK: - Input

    /// A key at `now` (`CatSession::handle`); its characters are for the key pop-up only, and
    /// go with the event. Dropped for a time that isn't one, and for a preview.
    pub fn handle_key(&mut self, e: KeyEvent, now: f64) {
        if !time_ok(now) {
            return;
        }
        if let Some(session) = self.live_mut() {
            session.set_now(now);
            session.handle(e);
        }
    }

    /// A stimulus at `now`. False, and nothing sent, for a time that isn't one or a preview.
    pub fn receive(&mut self, stimulus: &dyn Stimulus, now: f64) -> bool {
        if !time_ok(now) {
            return false;
        }
        let Some(session) = self.live_mut() else {
            return false;
        };
        session.set_now(now);
        session.receive(stimulus);
        true
    }

    /// The brain's config. False, and nothing changed, for a preview (its config is the
    /// sandbox's: set its options on the [`PreviewDriver`]).
    pub fn set_config(&mut self, config: BrainConfig) -> bool {
        let Some(session) = self.live_mut() else {
            return false;
        };
        session.cat_mut().brain.set_config(config);
        true
    }

    // MARK: - Look and keyboard

    pub fn set_theme(&mut self, theme: CatTheme) {
        self.renderer.set_theme(theme);
    }

    /// The key labels of the person's input source; keys left out show their symbol or US
    /// label (see [`labels_for`](crate::labels::labels_for)).
    pub fn set_labels(&mut self, labels: BTreeMap<KeyCode, String>) {
        self.renderer.set_labels(labels);
    }

    /// The keyboard's physical layout: set on both owners, the session's cat and the renderer,
    /// so they always agree.
    pub fn set_physical_layout(&mut self, layout: PhysicalLayout) {
        let geometry = KeyboardGeometry::make(layout);
        self.source
            .session_mut()
            .cat_mut()
            .set_geometry(geometry.clone());
        self.renderer.set_geometry(geometry);
    }

    /// The view's width in points and its backing scale (`layout(bounds:scale:)`; the height
    /// follows the canvas): key labels fade out on small cats. False, and nothing changed,
    /// unless the width is positive, finite and at most 1e6 and the scale positive, finite and
    /// at most 16.
    pub fn set_width(&mut self, pt: f64, scale: f64) -> bool {
        if !width_ok(pt) || !scale_ok(scale) {
            return false;
        }
        let canvas = CatLayout::standard().canvas;
        let bounds = Rect::new(0.0, 0.0, pt, pt * canvas.height / canvas.width);
        self.renderer.layout(bounds, scale);
        self.viewport = Viewport::new(pt, scale);
        true
    }

    /// The pixels a rasterizing shell draws into at the last width and scale, and the canvas
    /// transform; `None` before [`CatDriver::set_width`].
    pub fn viewport(&self) -> Option<Viewport> {
        self.viewport
    }

    /// The fonts the frames' text is measured with, and their damage told with: rasterize with
    /// these. The ones the driver was made with, or none.
    pub fn fonts(&self) -> &dyn Fonts {
        &*self.fonts
    }

    // MARK: - Switches

    /// Pauses or resumes the cat (hidden, covered, screen asleep). While paused, keys only count
    /// as activity, and pausing drops the pop-ups (session and renderer: draw or flush the
    /// display list right after, as no frame comes while paused). Returns whether the pause
    /// ended a purr the last step reported (`CatView.isPaused`): once, on the change to paused;
    /// from then [`last_info`](CatDriver::last_info) says it doesn't purr.
    pub fn set_paused(&mut self, on: bool) -> PurrEnded {
        let ended = on && !self.paused && self.purring;
        self.paused = on;
        self.source.session_mut().set_paused(on);
        if on {
            self.renderer.clear_popups();
            self.purring = false;
            self.last.purring = false;
        }
        PurrEnded(ended)
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Key pop-ups on or off (off: typed characters aren't kept at all).
    pub fn set_show_popups(&mut self, on: bool) {
        self.source.session_mut().show_popups = on;
    }

    /// The system's Reduce Motion.
    pub fn set_reduce_motion(&mut self, on: bool) {
        self.source.session_mut().cat_mut().set_reduce_motion(on);
    }

    /// Bedtime began or ended (the brain hears only a change). Ignored by a preview.
    pub fn set_bedtime(&mut self, on: bool) {
        if let Some(session) = self.live_mut() {
            session.set_bedtime(on);
        }
    }

    /// The cat may be picked up (the grab modifier held over it): it anticipates the grab.
    /// Ignored by a preview.
    pub fn set_grabbable(&mut self, on: bool) {
        if let Some(session) = self.live_mut() {
            session.cat_mut().set_anticipating_grab(on);
        }
    }

    // MARK: - Read-outs

    /// What the last step returned.
    pub fn last_info(&self) -> FrameInfo {
        self.last
    }

    /// The renderer's drawing, for the shell to show.
    pub fn display_list(&self) -> &DisplayList {
        self.renderer.display_list()
    }

    /// The options every step is drawn with.
    pub fn options(&self) -> RenderOptions {
        self.options
    }

    /// The current mode's name.
    pub fn mode_name(&self) -> &'static str {
        self.session().cat().brain.mode().name()
    }

    /// The cat's session: a preview's is its scene's.
    pub fn session(&self) -> &CatSession {
        self.source.session()
    }

    /// The person's cat's session; `None` for a preview, whose cat senses only its scene.
    pub fn live(&self) -> Option<&CatSession> {
        match &self.source {
            Source::Live(session) => Some(session),
            Source::Preview(_) => None,
        }
    }

    fn live_mut(&mut self) -> Option<&mut CatSession> {
        match &mut self.source {
            Source::Live(session) => Some(session),
            Source::Preview(_) => None,
        }
    }

    /// The preview, if this is one.
    pub fn preview(&self) -> Option<&PreviewDriver> {
        match &self.source {
            Source::Live(_) => None,
            Source::Preview(preview) => Some(preview),
        }
    }

    pub fn preview_mut(&mut self) -> Option<&mut PreviewDriver> {
        match &mut self.source {
            Source::Live(_) => None,
            Source::Preview(preview) => Some(preview),
        }
    }

    /// The renderer, to read. What changes it goes through the driver, so a frame's damage is
    /// told with what the frame was drawn with.
    pub fn renderer(&self) -> &Renderer {
        &self.renderer
    }
}

fn info(session: &CatSession, purring: bool) -> FrameInfo {
    FrameInfo {
        frame_rate: session.frame_rate(),
        purring,
        now: session.now(),
    }
}
