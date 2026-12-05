//! The app logic the Mac and desktop shells share: everything around the cat that isn't the OS.
//! `catav-ffi` (the Mac's C ABI) marshals over it; `catav-desktop` (Windows and Linux) calls it
//! directly. No OS crate, no threads, no OS folders: a shell hands in its clock, its readings,
//! its paths and its key events, and gets back what to draw, send and store.
//!
//! - [`app`]: the desktop's one entry point, everything from its catalog (the brain's config,
//!   the settings with their availability, the statistics, the driver).
//! - [`driver`]: a live cat or a preview stepped on the shell's clock and drawn each step, the
//!   pause rule, both geometry owners; [`preview`]: a feature's Settings scene; [`bounds`]: the
//!   numbers both take.
//! - [`form`]: Settings' sections generated from the catalog, and the one `apply` every change
//!   takes, with the effects the shell acts on.
//! - [`settings`]: an untrusted settings map checked against the catalog, the desktop's settings
//!   file; [`prefs`]: the app's own preferences; [`stats`]: the typing statistics and speed.
//! - [`senses`]: the polled senses' loop and the battery's rule; [`local_time`]: the local time
//!   and the time zone's city; [`labels`]: keycap labels from a layout; [`pacer`]: frame pacing;
//!   [`demo`]: demo typing; [`gate`]: the password-field gate; [`shortcut`]: the hide shortcut.
//!
//! Privacy: typed characters only pass through (a key event to the driver, the gate and the
//! stats); nothing here keeps, logs or prints them.

pub mod app;
pub mod bounds;
pub mod demo;
pub mod driver;
pub mod form;
pub mod gate;
pub mod labels;
pub mod local_time;
pub mod pacer;
pub mod prefs;
pub mod preview;
pub mod senses;
pub mod settings;
pub mod shortcut;
pub mod stats;
