//! The renderer the shells and `catav-snap` drive: `CatView`'s drawing half over
//! [`CatRenderer`]. Each step it draws the frame's pose, the pressed keys' change, and (on
//! screen) the session's pop-ups, keeping a [`DisplayList`] of the cat, its keyboard and props.

use crate::display_list::DisplayList;
use crate::raster::Fonts;
use crate::render::cat_renderer::CatRenderer;
use crate::render::prop_layers::PropArtRegistry;
use crate::theme::CatTheme;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::cat::CatFrame;
use catav_core::geom::Rect;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::KeyboardGeometry;
use catav_core::layout::CatLayout;
use catav_core::session::CatSession;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// How a frame is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RenderOptions {
    /// `true`: as Core Animation shows the layer tree on screen (the app): shadows from their
    /// `shadowPath`s (the ground shadows, keycap glows), arms ordered by `zPosition`, pop-ups,
    /// the Zzz and key-release fades. `false`: as `CALayer.render(in:)` draws it (catsnap, the
    /// parity reference): shadows from drawn content only, arms in sublayer order, no Core
    /// Animation animations, so no pop-ups or Zzz and released keys at their final color.
    pub on_screen: bool,
    /// Draw text: the key labels, the pop-ups' letters and the Zzz.
    pub text: bool,
    /// `true` (the Mac, whose layers Core Animation draws): on screen, the Zzz is handed to Core
    /// Animation rather than posed each frame. Each Z is drawn once, at its spawn pose with its
    /// [`Animation`](crate::display_list::Animation), and comes back the same every frame until
    /// it ends (the pop-ups and key-release fades are still posed each frame). `false`: every
    /// frame poses the Z's at its clock (a rasterizer, which draws each frame anew).
    pub core_animation: bool,
}

impl Default for RenderOptions {
    /// `render(in:)`'s picture, text included: what a renderer shows before its first frame.
    fn default() -> RenderOptions {
        RenderOptions {
            on_screen: false,
            text: true,
            core_animation: false,
        }
    }
}

/// Draws the cat a [`CatSession`] steps.
pub struct Renderer {
    cat: CatRenderer,
}

impl Renderer {
    /// A renderer showing the resting cat (`CatRenderer.init` draws it once), the standard
    /// catalog's props drawn by their standard art.
    pub fn new(theme: CatTheme, geometry: KeyboardGeometry, catalog: &BehaviorCatalog) -> Renderer {
        Renderer::with_art(theme, geometry, catalog, PropArtRegistry::standard())
    }

    /// The same, with `art` drawing the catalog's props.
    pub fn with_art(
        theme: CatTheme,
        geometry: KeyboardGeometry,
        catalog: &BehaviorCatalog,
        art: PropArtRegistry,
    ) -> Renderer {
        Renderer {
            cat: CatRenderer::new(geometry, theme, CatLayout::standard(), catalog, art),
        }
    }

    /// `layout(bounds:scale:)`: the view's bounds in points and its backing scale. What is drawn
    /// depends on them (key labels fade out on small views); the canvas's placement doesn't, the
    /// rasterizer's base transform does that.
    pub fn layout(&mut self, bounds: Rect, scale: f64) {
        self.cat.layout(bounds, scale);
    }

    pub fn set_theme(&mut self, theme: CatTheme) {
        self.cat.set_theme(theme);
    }

    /// A new keyboard: rebuilt, and every prop drawing dropped (they're made again next frame).
    /// The session's cat has its own copy (`Cat::set_geometry`): set both.
    pub fn set_geometry(&mut self, geometry: KeyboardGeometry) {
        self.cat.set_geometry(geometry);
    }

    /// The keyboard drawn.
    pub fn geometry(&self) -> &KeyboardGeometry {
        self.cat.geometry()
    }

    /// The key labels for the person's input source, by key; other keys keep their symbol or
    /// US label (`CatView.labels`).
    pub fn set_labels(&mut self, labels: BTreeMap<KeyCode, String>) {
        self.cat.set_labels(labels);
    }

    /// Draws `frame` (`CatView.step`'s drawing: `apply(pose)`, then the pressed keys' change).
    /// Drawing state (backlight smoothing, the settled snow's clock, fireworks slots,
    /// hysteresis) advances once per call, so call it exactly when Swift's renderer ran: every
    /// displayed step, only the last step of a skip.
    ///
    /// Call it right after the step that produced `frame` (`CatSession::step_to`, or `advance`
    /// over exactly one frame): it reads the session's clock and pop-ups at call time, and
    /// `CatFrame` carries no time of its own to check them against. Applying the frames of a
    /// multi-step `advance` afterwards gives each the batch's end clock and final pop-ups, so
    /// every release fades from the batch's end and at most one Z spawns per batch.
    ///
    /// Pop-ups float over the keys `session.popups()` names, and the Zzz and key-release fades
    /// follow the session's clock. Core Animation animates them from an opacity of 0 (and a
    /// released key to its final color), so `render(in:)` never shows one: they are drawn only
    /// `on_screen`, but their state advances in every call, as Swift's does.
    pub fn apply(&mut self, frame: &CatFrame, session: &CatSession, opts: RenderOptions) {
        self.cat.set_options(opts);
        self.cat.set_clock(session.now());
        self.cat.apply(&frame.pose);
        let pressed: BTreeSet<KeyCode> = frame.pressed_keys.iter().copied().collect();
        let down = self.cat.down_keys().clone();
        for &code in down.difference(&pressed) {
            self.cat.set_key(code, false);
        }
        for &code in pressed.difference(&down) {
            self.cat.set_key(code, true);
        }
        self.cat.apply_popups(session.popups());
    }

    /// Drops the bubbles and their typed text, display list included. The shell calls it
    /// alongside `CatSession::set_paused(true)`, which clears the session's copy: no frame is
    /// drawn while paused, so nothing else would end them.
    pub fn clear_popups(&mut self) {
        self.cat.clear_popups();
    }

    /// What measures the pop-ups' text (see [`CatRenderer::set_fonts`]).
    pub fn set_fonts(&mut self, fonts: Arc<dyn Fonts + Send + Sync>) {
        self.cat.set_fonts(fonts);
    }

    pub fn display_list(&self) -> &DisplayList {
        self.cat.display_list()
    }

    /// The cat's renderer, for what it shows (keys down, lighting, night).
    pub fn cat(&self) -> &CatRenderer {
        &self.cat
    }
}
