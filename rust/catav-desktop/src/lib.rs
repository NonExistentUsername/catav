//! Catav on Windows and Linux: the cat in a corner of the screen, above other windows, clicks
//! passing through but over its head and back (Alt-drag moves it), drawn by the core's raster.
//!
//! - [`app`]: the event loop and the frame loop (`FramePacer` with the desktop's rates,
//!   `CatDriver::step`, `render_region` of the damage, the presenter).
//! - [`present`]: the cat's window on each OS; [`pixels`]: the frame in each OS's format.
//! - [`keys`]: every key the person presses, as the cat's key events (Raw Input on Windows,
//!   evdev on Linux), and the text each types (`ToUnicodeEx`, xkbcommon).
//! - [`secure`]: password fields: the watcher of the focus (UI Automation on Windows, AT-SPI on
//!   Linux) and the keys' route through the password gate to the statistics and the cat.
//! - [`flow`]: the keys and the watchers' messages in their order, through the keyboard and the
//!   gate (the loop's, tested without a window).
//! - [`hotkey`]: the hide shortcut on Windows (`RegisterHotKey`; Linux's is matched in [`flow`]);
//!   [`autostart`]: launch at login (the Run key, an XDG autostart entry).
//! - [`hit`]: the head and back in the window's pixels; [`place`]: the window's corner, by the
//!   core's `Placement`, remembered per display.
//! - [`tray`]: the tray's menu and icon; [`instance`]: one cat a person (a second launch opens
//!   the first's Settings); [`store`]: the settings, preferences and statistics files.
//! - [`ui`]: Settings, the stats window and the first-run window, in egui on the CPU, each a
//!   window of the same loop.
//! - [`senses`]: the half-second tick: the idle time, the local time, a sleep's end.
//! - [`probe`]: the CPU probe and the command line; [`png`]: its screenshot; [`console`]: where
//!   the Windows app's text goes (it has no console window).
//!
//! The OS code is here only: `catav-shell` and the core are OS-free. Off Windows and Linux the
//! app doesn't run (the portable modules build and test everywhere).
//!
//! Privacy: no key, character or typed text is logged, printed or stored here.

#[cfg(any(windows, target_os = "linux"))]
pub mod app;
pub mod autostart;
pub mod console;
pub mod flow;
pub mod hit;
pub mod hotkey;
pub mod instance;
pub mod keys;
pub mod pixels;
pub mod place;
pub mod png;
pub mod present;
pub mod probe;
pub mod secure;
pub mod senses;
pub mod store;
pub mod tray;
pub mod ui;
