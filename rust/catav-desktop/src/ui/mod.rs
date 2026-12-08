//! Catav's own windows (phase 4b): Settings, the stats window and the first-run window, in egui,
//! painted by the app's CPU raster (no GL, spike verdict). Each is a plain winit window on the
//! app's one loop, made when opened and dropped when closed (`host`).
//!
//! - A window shows a [`View`]: what it lays out from the app's [`Model`] (a read-only snapshot),
//!   and the [`Action`]s the person asked for, which the app carries out (every change through
//!   `Cat::apply`, the one path `catav_shell::form::apply` describes).
//! - [`painter`]: a window's paints without the OS: egui's pass and the raster, or a cat pane's
//!   frame alone, its damage only; [`raster`]: egui's triangles into a frame of pixels, and a cat
//!   pane's pixels straight in; [`pane`]: a cat drawn into a rectangle of a window (a ▶ preview,
//!   the Cat tab's demo); [`fonts`]: the text's faces (the system's UI font over the bundled
//!   Noto subsets).
//! - [`settings`]: the Settings window's view, its tabs generated from the core's catalog;
//! - [`stats`]: the statistics window, the Mac's menu bar popover;
//! - [`welcome`]: the first-run window, four steps;
//! - [`style`]: their look: the type scale, the 8-pt grid, both themes' colours.
//!
//! The views, the painter, the raster and the fonts build and test on every OS; the host is
//! Windows' and Linux's.

use crate::keys::KeyboardAccess;
use crate::secure::Detection;
use catav_core::behavior::module_settings::ModuleSettings;
use catav_shell::app::Desktop;
use catav_shell::form::{Change, Section};
use catav_shell::prefs::AppPrefs;
use catav_shell::stats::Report;
use std::time::Instant;

pub mod fonts;
#[cfg(any(windows, target_os = "linux"))]
pub mod host;
pub mod painter;
pub mod pane;
pub mod raster;
pub mod settings;
pub mod stats;
pub mod style;
pub mod welcome;

/// Which of the app's windows: at most one of each is open.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Surface {
    Settings,
    /// The statistics, a popover (the tray's left click).
    Stats,
    /// The first run.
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

/// The OS the windows' words are for (the keyboard's access, the password fields, the keys'
/// names).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum System {
    Windows,
    Linux,
}

impl System {
    /// The one the app runs on (Linux off Windows: the portable builds' tests).
    pub const CURRENT: System = if cfg!(windows) {
        System::Windows
    } else {
        System::Linux
    };
}

/// What the app shows its windows: a snapshot made each time they paint (only while one is
/// open).
#[derive(Clone, PartialEq, Debug)]
pub struct Model {
    /// Light or dark, as the system says (`host::system_theme`).
    pub theme: egui::Theme,
    pub system: System,
    /// The app's preferences (size, pop-ups, the cat's look).
    pub prefs: AppPrefs,
    /// The module settings (switches and options).
    pub modules: ModuleSettings,
    /// Settings › Behavior's sections for `modules` (`Desktop::sections`).
    pub sections: Vec<Section>,
    /// Whether the keyboard can be read; `None` until the reader has looked.
    pub keyboard: Option<KeyboardAccess>,
    /// Whether the keyboard rule is installed already (a package put it in place): the commands
    /// shown then only reload the rules.
    pub rule_installed: bool,
    /// Whether password fields can be told; `None` until the watcher has said.
    pub detection: Option<Detection>,
    /// The time zone's IANA id, as the time sense resolves it (Night eyes' estimate).
    pub zone: Option<String>,
    /// The keycap labels in the person's layout (empty until made), for Settings' cats.
    pub labels: crate::keys::Labels,
    /// What the hide shortcut's recorder shows.
    pub shortcut: ShortcutUi,
    /// What the statistics window shows; made only while it is open.
    pub stats: Option<StatsData>,
}

/// The hide shortcut's recorder, as the app has it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct ShortcutUi {
    /// The next chord the app reads is the new shortcut.
    pub recording: bool,
    /// A word beside the recorder.
    pub note: Option<catav_shell::shortcut::Note>,
}

/// The figures of the statistics window (the Mac's `AppModel` for its popover).
#[derive(Clone, PartialEq, Debug, Default)]
pub struct StatsData {
    /// The brain's status line, "Watching you type".
    pub status: String,
    /// Today, the week, the streak, the Monday recap; `None` if the day isn't known.
    pub report: Option<Report>,
    /// The typing speed over the last minute, if there is one.
    pub wpm: Option<f64>,
    /// A password field has the focus (or the session is locked): the cat isn't looking.
    pub gated: bool,
}

impl Model {
    /// The windows' model of `prefs` and `modules` on `desktop`, light, nothing yet known of the
    /// keyboard, the password fields or the zone.
    pub fn new(desktop: &Desktop, prefs: AppPrefs, modules: ModuleSettings) -> Model {
        Model {
            sections: desktop.sections(&modules),
            prefs,
            modules,
            ..Model::default()
        }
    }
}

impl Default for Model {
    fn default() -> Model {
        Model {
            theme: egui::Theme::Light,
            system: System::CURRENT,
            prefs: AppPrefs::desktop(),
            modules: ModuleSettings::default(),
            sections: vec![],
            keyboard: None,
            rule_installed: false,
            detection: None,
            zone: None,
            labels: crate::keys::Labels::default(),
            shortcut: ShortcutUi::default(),
            stats: None,
        }
    }
}

/// What a window's view asks of the app.
#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    /// Close this window.
    Close,
    /// A setting changed: the app makes it through `Cat::apply`.
    Change(Change),
    /// Erase the typing statistics (asked twice first).
    ResetStats,
    /// Nap Now: the cat falls asleep until a key or a stroke.
    Nap,
    /// Start (`true`) or stop recording the hide shortcut: the app takes the next chord from the
    /// keys it reads, and registers nothing meanwhile.
    Record(bool),
    /// Open Settings (and close this window).
    OpenSettings,
    /// Quit Catav.
    Quit,
}

/// A window's contents.
pub trait View {
    /// The window's title.
    fn title(&self) -> &str;

    /// The window's size, in points.
    fn size(&self) -> (f32, f32);

    /// Whether it is a popover: no frame, on top, opened next to the tray icon, closed when it
    /// loses the focus.
    fn popover(&self) -> bool {
        false
    }

    /// Lays the window out from `model`; what the person asked for. egui may lay a frame out
    /// more than once: only the last pass's actions count.
    fn ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Vec<Action>;

    /// When the view must lay out again without input (live text); `None`: only on input or
    /// when egui asks.
    fn wants_repaint(&self, _now: Instant) -> Option<Instant> {
        None
    }

    /// Whether a pass asked for only by [`View::wants_repaint`] (no input, nothing egui asked)
    /// has something new to show from `model`. The view moves its own due time on when it says
    /// no: the pass, its raster and its present are skipped.
    fn changed(&mut self, _model: &Model, _now: Instant) -> bool {
        true
    }

    /// A pass was laid out at `now`, the time the loop gave it (not the clock's: the view's own
    /// timers count from it).
    fn painted(&mut self, _now: Instant) {}

    /// The cat pane it shows (a playing preview, the Cat tab's demo), if any: its frames are
    /// stepped and drawn without egui (`painter`).
    fn pane(&mut self) -> Option<&mut pane::CatPane> {
        None
    }

    /// Shows the page named `name` (a tab: "general", "cat", …), for the probe's screenshots.
    /// False if it has none of that name.
    fn show_page(&mut self, _name: &str) -> bool {
        false
    }
}
