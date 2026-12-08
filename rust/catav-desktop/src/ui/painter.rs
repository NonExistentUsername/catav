//! A window's paints, without the OS (the host gives it egui's input and presents what it
//! painted): either a pass, where egui lays the view out, the raster paints every pixel and the
//! view's cat pane is drawn over its rectangle; or, when only the pane's frame is due, the pane's
//! frame alone, its damage copied into the frame and nothing else (spike §8's cuts: egui doesn't
//! run, and only the pane's changed pixels are redrawn and presented; Review Focus 5).
//!
//! - **When:** input asks for a pass at once ([`Painter::wake`]); egui asks through its
//!   `repaint_delay`, and the view through `wants_repaint`, at most 60 passes a second (no
//!   vsync here; a pass the view alone asked for is skipped if it has nothing new,
//!   `View::changed`); the pane at its own frame rate ([`Painter::pane_due`]). Untouched, with no pane
//!   playing, nothing is due ([`Painter::due`] is `None`).
//! - **Minimized** (a zero size): passes run (egui's textures follow) without pixels, and the
//!   pane rests until the window shows again (its next pass).
//! - **Unfocused or covered** ([`Painter::rest`], the host's `Focused` and `Occluded`): the pane
//!   holds its frame and its clock, and asks for none; passes draw the same cat. With the focus
//!   back it plays on from where it was.
//! - **Popups** (a combo's list, a tooltip) stay over the pane: its pixels skip what they cover.

use super::pane::CatPane;
use super::raster::{self, Frame, Textures};
use super::{Action, Model, View};
use catav_draw::raster::PixelRect;
use egui::{FontDefinitions, Order, RawInput, ViewportId};
use std::time::{Duration, Instant};

/// The shortest gap between two passes the window asks for itself (input, egui's animations):
/// 60 a second, as a display's refresh would hold them.
pub const MIN_FRAME: Duration = Duration::from_micros(16_667);

/// What a paint changed in the frame, for the host to present.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Painted {
    /// Every pixel (a pass).
    Whole,
    /// Only these pixels (a pane's frame).
    Rect(PixelRect),
    /// None.
    Nothing,
}

/// A paint's outcome: what the view asked for, egui's output for the OS (a pass's), and what to
/// present.
pub struct Pass {
    pub actions: Vec<Action>,
    pub platform: Option<egui::PlatformOutput>,
    pub painted: Painted,
}

impl Pass {
    fn nothing() -> Pass {
        Pass {
            actions: vec![],
            platform: None,
            painted: Painted::Nothing,
        }
    }
}

/// How many passes and pane frames painted (the probe's count).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Counts {
    pub passes: u64,
    pub pane_frames: u64,
}

/// A view, its egui context and the frame the raster paints.
pub struct Painter {
    view: Box<dyn View>,
    ctx: egui::Context,
    frame: Frame,
    textures: Textures,
    /// The theme the context was given.
    theme: Option<egui::Theme>,
    /// When egui's next pass is due (input waiting: at once).
    repaint_at: Option<Instant>,
    /// When the last pass ran.
    painted_at: Option<Instant>,
    /// The pane's next frame as of the last paint (`None`: no pane playing).
    pane_at: Option<Instant>,
    /// What egui's popups and tooltips cover, in pixels, as of the last pass.
    covered: Vec<PixelRect>,
    counts: Counts,
    /// The window is unfocused or covered: the pane rests ([`Painter::rest`]).
    resting: bool,
}

impl Painter {
    /// `view`, its text in `fonts` (from before the first pass).
    pub fn new(view: Box<dyn View>, fonts: FontDefinitions) -> Painter {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts);
        super::style::install(&ctx);
        Painter {
            view,
            ctx,
            frame: Frame::new(0, 0),
            textures: Textures::new(),
            theme: None,
            repaint_at: None,
            painted_at: None,
            pane_at: None,
            covered: vec![],
            counts: Counts::default(),
            resting: false,
        }
    }

    pub fn ctx(&self) -> &egui::Context {
        &self.ctx
    }

    pub fn view_mut(&mut self) -> &mut dyn View {
        &mut *self.view
    }

    /// The view's cat pane, if it shows one.
    pub fn pane(&mut self) -> Option<&mut CatPane> {
        self.view.pane()
    }

    /// The pixels last painted.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    pub fn counts(&self) -> Counts {
        self.counts
    }

    /// Input came at `now` (or the view changed): a pass is due at the loop's turn.
    pub fn wake(&mut self, now: Instant) {
        self.repaint_at = Some(self.repaint_at.map_or(now, |at| at.min(now)));
    }

    /// The window lost the focus or is covered whole (`true`), or is back (`false`), at `now`:
    /// at rest, the pane holds its frame and its clock and asks for no frame (a pass draws the
    /// same cat); back, it plays on from there, its next frame due at once.
    pub fn rest(&mut self, resting: bool, now: Instant) {
        if self.resting == resting {
            return;
        }
        self.resting = resting;
        if let Some(pane) = self.view.pane() {
            if resting {
                pane.hold(now);
            } else {
                pane.resume(now);
            }
        }
        self.pane_at = if resting { None } else { self.pane_next(now) };
    }

    /// When egui's next pass is due, as it asked (input: at once); `None`: only on input.
    pub fn pass_due(&self) -> Option<Instant> {
        self.repaint_at
    }

    /// When the pane's next frame is due; `None` when no pane plays.
    pub fn pane_due(&self) -> Option<Instant> {
        self.pane_at
    }

    /// When a pass is due as of `now`: egui's, or the view's own, no sooner than [`MIN_FRAME`]
    /// after the last.
    fn next_pass(&self, now: Instant) -> Option<Instant> {
        let asked = match (self.repaint_at, self.view.wants_repaint(now)) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }?;
        let earliest = self.painted_at.and_then(|at| at.checked_add(MIN_FRAME));
        Some(earliest.map_or(asked, |e| asked.max(e)))
    }

    /// When it next paints without the OS asking, as of `now`: a pass or the pane's frame;
    /// `None` when nothing is due.
    pub fn due(&self, now: Instant) -> Option<Instant> {
        match (self.next_pass(now), self.pane_at) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// A pass at `now`: egui lays the view out from `model` with `raw` input, the raster paints
    /// the frame at `size` pixels (none at a zero size: minimized), and the pane is drawn over
    /// its rectangle, stepped first if its frame is due.
    pub fn paint(&mut self, raw: RawInput, size: [u32; 2], model: &Model, now: Instant) -> Pass {
        if self.theme != Some(model.theme) {
            self.ctx.set_theme(model.theme);
            self.theme = Some(model.theme);
        }
        let mut actions = vec![];
        let view = &mut self.view;
        let out = self.ctx.run_ui(raw, |ui| actions = view.ui(ui, model));
        self.counts.passes += 1;
        self.painted_at = Some(now);
        self.view.painted(now);
        // `Duration::MAX`: only on input.
        self.repaint_at = out
            .viewport_output
            .get(&ViewportId::ROOT)
            .and_then(|v| now.checked_add(v.repaint_delay));
        // The textures follow egui's every pass, painted or not (the font atlas grows).
        self.textures.set(&out.textures_delta);
        let shown = size[0] > 0 && size[1] > 0;
        let painted = if shown {
            let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point);
            let clear = self.ctx.global_style().visuals.panel_fill;
            raster::paint(
                &mut self.frame,
                size,
                out.pixels_per_point,
                &prims,
                &self.textures,
                clear,
            );
            self.covered = self.ctx.memory(|m| {
                let px = |v: f32, round: fn(f32) -> f32| round(v * out.pixels_per_point) as i32;
                m.areas()
                    .visible_layer_ids()
                    .into_iter()
                    .filter(|layer| layer.order != Order::Background)
                    .filter_map(|layer| m.area_rect(layer.id))
                    .map(|r| {
                        let (min, max) = (r.min, r.max);
                        PixelRect::new(
                            px(min.x, f32::floor),
                            px(min.y, f32::floor),
                            px(max.x, f32::ceil),
                            px(max.y, f32::ceil),
                        )
                    })
                    .collect()
            });
            if let Some(pane) = self.view.pane() {
                // At rest only a pane with no frame yet draws one (made, or placed anew): the
                // still cat it holds.
                if self.resting {
                    pane.hold(now);
                }
                if pane.is_due(now) && (!self.resting || pane.next_frame().is_none()) {
                    pane.step(now);
                }
                if let Some(rect) = pane.rect() {
                    for piece in uncovered(rect, &self.covered) {
                        pane.draw(&mut self.frame, Some(piece));
                    }
                }
            }
            Painted::Whole
        } else {
            Painted::Nothing
        };
        self.textures.free(&out.textures_delta);
        // A pane rests while its window is minimized (its next pass wakes it), unfocused or
        // covered ([`Painter::rest`]).
        self.pane_at = if shown && !self.resting {
            self.pane_next(now)
        } else {
            None
        };
        Pass {
            actions,
            platform: Some(out.platform_output),
            painted,
        }
    }

    /// The pane's next frame after a paint at `now` (due at once: now).
    fn pane_next(&mut self, now: Instant) -> Option<Instant> {
        let pane = self.view.pane()?;
        Some(pane.next_frame().unwrap_or(now))
    }

    /// What's due at `now`: a pass (`input` gives egui's input and `model` the app's, made only
    /// then), else the pane's frame alone, else nothing. `size`: the window's in pixels (zero:
    /// minimized).
    pub fn paint_if_due(
        &mut self,
        now: Instant,
        input: impl FnOnce() -> RawInput,
        size: [u32; 2],
        model: impl FnOnce() -> Model,
    ) -> Pass {
        if self.next_pass(now).is_some_and(|at| at <= now) {
            let model = model();
            // Only the view's own timer: it looks at the figures first.
            let by_view = self.repaint_at.is_none_or(|at| at > now);
            if by_view && !self.view.changed(&model, now) {
                return Pass::nothing();
            }
            return self.paint(input(), size, &model, now);
        }
        if self.pane_at.is_none_or(|at| at > now) {
            return Pass::nothing();
        }
        if size[0] == 0 || size[1] == 0 || [self.frame.width(), self.frame.height()] != size {
            // Minimized, or resized since the last pass (which is on its way): the pane waits.
            self.pane_at = None;
            return Pass::nothing();
        }
        let mut changed = None;
        if let Some(pane) = self.view.pane() {
            changed = pane.step(now);
            if let Some(rect) = changed {
                for piece in uncovered(rect, &self.covered) {
                    pane.draw(&mut self.frame, Some(piece));
                }
            }
        }
        self.counts.pane_frames += 1;
        self.pane_at = self.pane_next(now);
        Pass {
            painted: changed.map_or(Painted::Nothing, Painted::Rect),
            ..Pass::nothing()
        }
    }
}

/// The parts of `rect` none of `covers` overlaps: at most four bands around each cover.
fn uncovered(rect: PixelRect, covers: &[PixelRect]) -> Vec<PixelRect> {
    let mut pieces = vec![rect];
    for c in covers {
        pieces = pieces
            .into_iter()
            .flat_map(|p| {
                let Some(hit) = p.clip(c.x0, c.y0, c.x1, c.y1) else {
                    return vec![p];
                };
                [
                    PixelRect::new(p.x0, p.y0, p.x1, hit.y0),
                    PixelRect::new(p.x0, hit.y1, p.x1, p.y1),
                    PixelRect::new(p.x0, hit.y0, hit.x0, hit.y1),
                    PixelRect::new(hit.x1, hit.y0, p.x1, hit.y1),
                ]
                .into_iter()
                .filter(|r| r.x0 < r.x1 && r.y0 < r.y1)
                .collect()
            })
            .collect();
    }
    pieces
}
