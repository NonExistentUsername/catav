//! The cat's window and what draws it, one per OS. winit keeps the event loop; the window is the
//! presenter's (ecosystem study §1):
//! - **Windows** ([`windows`]): our own `CreateWindowExW` layered window (winit drops
//!   `WS_EX_LAYERED` from its own windows), drawn with `UpdateLayeredWindowIndirect` from a
//!   premultiplied BGRA DIB and the damage as `prcDirty`; click-through but over the head and
//!   back, by toggling `WS_EX_TRANSPARENT` from a cursor poll at each frame.
//! - **Linux** ([`x11`]): a winit window with a 32-bit ARGB visual (an X11 client, XWayland on
//!   Wayland desktops), drawn through softbuffer's X11 backend, whose alpha survives (Task 6's
//!   spike); its SHAPE input region is the head and back; `_NET_WM_STATE_ABOVE`,
//!   `SKIP_TASKBAR`, `SKIP_PAGER` and `STICKY`.
//!
//! The window's size is the frame's: a frame of a new size (a new scale) resizes it.

use crate::place::{Display, ScreenRect};
use crate::png::Shot;
use catav_draw::raster::{Damage, PixelRect};
use tiny_skia::Pixmap;

#[cfg(windows)]
pub mod windows;
#[cfg(target_os = "linux")]
pub mod x11;

/// The pointer, in pixels from the cat window's top-left corner, and whether Alt and a button
/// (left, middle or right) are held.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PointerState {
    pub x: f64,
    pub y: f64,
    pub alt: bool,
    pub button: bool,
}

/// What happened to the window between frames.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Signal {
    /// The person began to Alt-drag the cat.
    DragBegan,
    /// And put it down.
    DragEnded,
    /// The window is on a display of another scale now (moved there, or its setting changed).
    Scale(f64),
    /// The window manager moved the window (X11): with a pointer `button` and `alt` held as it
    /// came, the person's move (window managers that take Alt-drag themselves: Xfce, KDE,
    /// Cinnamon); else the window manager's own (a display unplugged, the window mapped again,
    /// its rules).
    Moved { button: bool, alt: bool },
    /// The OS lost the window's pixels (X11's Expose): the next frame is drawn whole.
    Exposed,
    /// The session is ending (Windows asks before a log-off or shut-down): save now, it may not
    /// come back.
    EndSession,
    /// The window was asked to close, or the session ended: the app quits.
    Closed,
}

/// The frames the presenter failed to show, and why the last one failed.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Failures {
    pub count: u64,
    pub last: Option<String>,
}

impl Failures {
    pub fn add(&mut self, why: String) {
        self.count += 1;
        self.last = Some(why);
    }
}

/// The cat's window, on one OS.
pub trait Presenter {
    /// Shows `frame` (premultiplied RGBA, the window's size): where `damage` says it changed
    /// since the last frame shown, all of it at a new size (the window takes the frame's size)
    /// or when the OS's buffer is new.
    fn present(&mut self, frame: &Pixmap, damage: &Damage);

    /// The frames that couldn't be shown so far (the probe reports them).
    fn failures(&self) -> &Failures;

    /// Moves the window's top-left corner to (`x`, `y`), in screen pixels.
    fn move_to(&mut self, x: i32, y: i32);

    /// Where the window is on screen, in pixels.
    fn frame(&self) -> Option<ScreenRect>;

    /// The displays now, each with its work area and scale.
    fn displays(&self) -> Vec<Display>;

    /// Shows or hides the window (hidden: nothing is presented until it shows again, drawn
    /// whole).
    fn set_visible(&mut self, on: bool);

    /// The rects, in window pixels, that take the pointer (the head and back); clicks
    /// anywhere else pass through.
    fn set_hit_region(&mut self, rects: &[PixelRect]);

    /// The scale of the display the window is on (1 = 96 dpi).
    fn scale(&self) -> f64;

    /// Where the pointer is, if the OS shows it to the app (not over Wayland windows). Called
    /// once a frame: Windows takes it as its cursor poll.
    fn pointer(&mut self) -> Option<PointerState>;

    /// What happened to the window since the last call, oldest first.
    fn signals(&mut self) -> Vec<Signal>;

    /// The window's pixels as the OS holds them.
    fn screenshot(&mut self) -> Option<Shot>;

    /// The window, for the probe's log: its id and pixel format.
    fn describe(&self) -> String;
}
