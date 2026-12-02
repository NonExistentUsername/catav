//! The renderer the shells and `catav-snap` drive: `Render/CatRenderer.swift`'s public half. It
//! keeps a [`DisplayList`] of the cat, its keyboard and props, updated once per drawn frame.
//!
//! For now a stub with the final signatures that draws nothing (ruling R1); Task 6 fills it in.

use crate::display_list::{DisplayList, Node, NodeId};
use crate::theme::CatTheme;
use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::cat::CatFrame;
use catav_core::geom::Rect;
use catav_core::keyboard::keyboard_geometry::KeyboardGeometry;
use catav_core::session::CatSession;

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
}

/// Draws the cat a [`CatSession`] steps.
pub struct Renderer {
    list: DisplayList,
}

impl Renderer {
    pub fn new(
        _theme: CatTheme,
        _geometry: KeyboardGeometry,
        _catalog: &BehaviorCatalog,
    ) -> Renderer {
        Renderer {
            list: DisplayList {
                root: Node::group(NodeId::new("root"), vec![]),
            },
        }
    }

    /// `layout(bounds:scale:)`: the view's bounds in points and its backing scale. What is drawn
    /// depends on them (key labels fade out on small views); the canvas's placement doesn't, the
    /// rasterizer's base transform does that.
    pub fn layout(&mut self, _bounds: Rect, _scale: f64) {}

    pub fn set_theme(&mut self, _theme: CatTheme) {}

    /// A new keyboard: rebuilt, and every prop drawing dropped (they're made again next frame).
    pub fn set_geometry(&mut self, _geometry: KeyboardGeometry) {}

    /// Draws `frame` (`CatView.step`'s drawing: `apply(pose)`, the pressed keys' diff and the
    /// pop-ups of the session). Drawing state (backlight smoothing, the settled snow's clock,
    /// fireworks slots, hysteresis) advances once per call, so call it exactly when Swift's
    /// renderer ran: every step of an advance, only the last step of a skip.
    pub fn apply(&mut self, _frame: &CatFrame, _session: &CatSession, _opts: RenderOptions) {}

    pub fn display_list(&self) -> &DisplayList {
        &self.list
    }
}
