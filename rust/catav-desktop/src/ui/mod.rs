//! Catav's own windows (phase 4b): Settings, the stats window and the first-run window, in egui,
//! painted by the app's CPU raster (no GL, spike verdict). Each is a plain winit window on the
//! app's one loop, made when opened and dropped when closed (`host`).
//!
//! - A window shows a [`View`]: what it lays out from the app's [`Model`] (a read-only snapshot),
//!   and the [`Action`]s the person asked for, which the app carries out.
//! - [`raster`]: egui's triangles into a frame of pixels, and a cat pane's pixels straight in;
//!   [`fonts`]: the text's faces (the system's UI font over the bundled Noto subsets).
//! - [`settings`]: the Settings window's view.
//!
//! The views, the raster and the fonts build and test on every OS; the host is Windows' and
//! Linux's.

use std::time::Instant;

pub mod fonts;
#[cfg(any(windows, target_os = "linux"))]
pub mod host;
pub mod raster;
pub mod settings;

/// Which of the app's windows: at most one of each is open.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Surface {
    Settings,
    /// The statistics (the tray's left click, Task 4).
    Stats,
    /// The first run (Task 8).
    Welcome,
}

impl Surface {
    /// Its name in the app's messages and on the command line (`--open settings`).
    pub fn name(self) -> &'static str {
        match self {
            Surface::Settings => "settings",
            Surface::Stats => "stats",
            Surface::Welcome => "welcome",
        }
    }
}

/// What the app shows its windows: a snapshot made each time they paint.
#[derive(Clone, PartialEq, Debug)]
pub struct Model {
    /// Light or dark, as the system says (`host::system_theme`).
    pub theme: egui::Theme,
}

impl Default for Model {
    fn default() -> Model {
        Model {
            theme: egui::Theme::Light,
        }
    }
}

/// What a window's view asks of the app.
#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    /// Close this window.
    Close,
}

/// A window's contents.
pub trait View {
    /// The window's title.
    fn title(&self) -> &str;

    /// The window's size, in points.
    fn size(&self) -> (f32, f32);

    /// Lays the window out from `model`; what the person asked for. egui may lay a frame out
    /// more than once: only the last pass's actions count.
    fn ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Vec<Action>;

    /// When the view must paint again without input (a playing preview's next frame); `None`:
    /// only on input or when egui asks.
    fn wants_repaint(&self, _now: Instant) -> Option<Instant> {
        None
    }
}
