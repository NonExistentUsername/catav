//! Where the cat's window goes on screen, by the core's `Placement` (the Mac's rules, y up) at
//! the edge of the OS's pixels (y down):
//! - **The flip:** a y-down rect is the core's with y negated ([`flip`], [`unflip`]): one space
//!   for every display, in which the core's "bottom" (its `min_y`) is the screen's bottom.
//! - **Displays** ([`Display`]): each with an id that survives restarts and replugging
//!   ([`display_id`]: a hash of Windows' monitor device name, X11's RandR output name), its
//!   frame, its work area (less the taskbar or panels) and its scale.
//! - **The anchor** (`CornerAnchor`, in the preferences as the Mac keeps it): the corner of the
//!   display the cat was put down nearest, and its inward offset in that display's points, so it
//!   means the same at another scale. With no anchor the cat goes to the bottom-right corner, 16
//!   points in ([`position`]); its display is the anchor's, else the preferred one, else the
//!   primary ([`target_display`]).
//! - **Putting it down** ([`settle`]): the window is kept inside its display's work area (the one
//!   its centre is on, [`display_of`]) and the anchor taken from where it is.

use catav_core::geom::{Rect, Size, Vector};
use catav_core::placement::{CornerAnchor, Placement};
use std::collections::BTreeMap;

/// A rect of the screen in pixels: its top-left corner and size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl ScreenRect {
    pub fn new(x: i32, y: i32, width: u32, height: u32) -> ScreenRect {
        ScreenRect {
            x,
            y,
            width,
            height,
        }
    }

    fn right(&self) -> i64 {
        i64::from(self.x) + i64::from(self.width)
    }

    fn bottom(&self) -> i64 {
        i64::from(self.y) + i64::from(self.height)
    }

    /// The part of `self` inside `other`; `None` if they don't meet.
    pub fn intersection(&self, other: &ScreenRect) -> Option<ScreenRect> {
        let x0 = i64::from(self.x).max(i64::from(other.x));
        let y0 = i64::from(self.y).max(i64::from(other.y));
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        (x0 < x1 && y0 < y1)
            .then(|| ScreenRect::new(x0 as i32, y0 as i32, (x1 - x0) as u32, (y1 - y0) as u32))
    }

    /// Whether the pixel (`x`, `y`) is in it.
    pub fn contains(&self, x: i64, y: i64) -> bool {
        x >= i64::from(self.x) && x < self.right() && y >= i64::from(self.y) && y < self.bottom()
    }

    /// Its centre pixel.
    pub fn center(&self) -> (i64, i64) {
        (
            i64::from(self.x) + i64::from(self.width) / 2,
            i64::from(self.y) + i64::from(self.height) / 2,
        )
    }

    fn area(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

/// The margin between the cat and the work area's edges, in pixels at `scale`: 16 points.
pub fn margin(scale: f64) -> i32 {
    (Placement::MARGIN * scale).round() as i32
}

/// The work area of the display `monitor`: `workarea` (the window manager's, which may span
/// every display) where it meets the display, else the whole display.
pub fn work_area(monitor: ScreenRect, workarea: Option<ScreenRect>) -> ScreenRect {
    workarea
        .and_then(|w| w.intersection(&monitor))
        .unwrap_or(monitor)
}

/// A display, in the OS's pixels (y down).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Display {
    /// Stable across restarts ([`display_id`]).
    pub id: u32,
    pub frame: ScreenRect,
    /// The frame less the taskbar or panels.
    pub work: ScreenRect,
    /// Pixels a point (1 = 96 dpi).
    pub scale: f64,
    /// The OS's primary display.
    pub primary: bool,
}

/// The id of the display the OS calls `name` (Windows: the monitor's device name,
/// `\\.\DISPLAY1`; X11: the RandR output's, `HDMI-1`): FNV-1a, 32 bits, so the same name gives
/// the same id in every run and version (unlike `HMONITOR`s and X ids, which are per session).
pub fn display_id(name: &str) -> u32 {
    name.bytes().fold(0x811c_9dc5u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// A y-down rect in the core's y-up space: y negated, so the screen's bottom edge is the core's
/// `min_y`.
pub fn flip(r: ScreenRect) -> Rect {
    Rect::new(
        f64::from(r.x),
        -(f64::from(r.y) + f64::from(r.height)),
        f64::from(r.width),
        f64::from(r.height),
    )
}

/// The core's y-up rect in y-down pixels ([`flip`] undone), rounded to whole pixels (`as`
/// saturates: within `i32`, sizes not negative).
pub fn unflip(r: &Rect) -> ScreenRect {
    let px = |v: f64| v.round() as i32;
    let size = |v: f64| v.round() as u32;
    ScreenRect::new(
        px(r.min_x()),
        px(-r.max_y()),
        size(r.width()),
        size(r.height()),
    )
}

/// The display the cat goes on: the anchor's if it is attached, else the preferred one (the
/// preferences' `displayID`), else the primary, else the lowest id (as `Placement::target_frame`
/// picks). `None` without displays.
pub fn target_display<'a>(
    displays: &'a [Display],
    anchor: Option<&CornerAnchor>,
    preferred: Option<u32>,
) -> Option<&'a Display> {
    let find = |id: u32| displays.iter().find(|d| d.id == id);
    anchor
        .and_then(|a| find(a.display_id))
        .or_else(|| preferred.and_then(find))
        .or_else(|| displays.iter().find(|d| d.primary))
        .or_else(|| displays.iter().min_by_key(|d| d.id))
}

/// The top-left corner of a `size` (pixels) window on `display`: at `anchor`'s corner and offset
/// (points, so times the display's scale), whichever display it was taken on, else the
/// bottom-right corner 16 points in; kept inside the work area (`Placement::frame`, `clamp`).
pub fn position(display: &Display, anchor: Option<&CornerAnchor>, size: (u32, u32)) -> (i32, i32) {
    let visible = flip(display.work);
    let size = Size::new(f64::from(size.0), f64::from(size.1));
    let frame = match anchor {
        Some(a) => {
            let in_pixels = CornerAnchor {
                display_id: display.id,
                corner: a.corner,
                offset: Vector::new(a.offset.dx * display.scale, a.offset.dy * display.scale),
            };
            let frames = BTreeMap::from([(display.id, visible)]);
            Placement::frame(&in_pixels, size, &frames, display.id)
        }
        None => Placement::clamp(
            &Rect::new(
                visible.max_x() - f64::from(margin(display.scale)) - size.width,
                visible.min_y() + f64::from(margin(display.scale)),
                size.width,
                size.height,
            ),
            &visible,
        ),
    };
    let r = unflip(&frame);
    (r.x, r.y)
}

/// The display `window` is on: the one its centre is on, else the one it overlaps most, else
/// the primary, else the first. `None` without displays.
pub fn display_of(displays: &[Display], window: ScreenRect) -> Option<&Display> {
    let (cx, cy) = window.center();
    displays
        .iter()
        .find(|d| d.frame.contains(cx, cy))
        .or_else(|| {
            displays
                .iter()
                .filter_map(|d| Some((d, d.frame.intersection(&window)?.area())))
                .max_by_key(|(_, area)| *area)
                .map(|(d, _)| d)
        })
        .or_else(|| displays.iter().find(|d| d.primary))
        .or_else(|| displays.first())
}

/// The cat put down at `window`: where it should be (moved the least to be inside its display's
/// work area), and the anchor to remember (offset in that display's points). `None` without
/// displays.
pub fn settle(displays: &[Display], window: ScreenRect) -> Option<(ScreenRect, CornerAnchor)> {
    let display = display_of(displays, window)?;
    let visible = flip(display.work);
    let kept = unflip(&Placement::clamp(&flip(window), &visible));
    let mut anchor = Placement::anchor(&flip(kept), &visible, display.id);
    let scale = if display.scale.is_finite() && display.scale > 0.0 {
        display.scale
    } else {
        1.0
    };
    anchor.offset = Vector::new(anchor.offset.dx / scale, anchor.offset.dy / scale);
    Some((kept, anchor))
}

/// The pointer's offset from the window's corner while dragging, at a new scale: the cat grows
/// or shrinks about the corner, so the point under the pointer moves with it. Kept as it is for
/// a scale that isn't one.
pub fn rescale_offset(offset: (i32, i32), from: f64, to: f64) -> (i32, i32) {
    let ok = |s: f64| s.is_finite() && s > 0.0;
    if !ok(from) || !ok(to) {
        return offset;
    }
    let k = to / from;
    let scale = |v: i32| (f64::from(v) * k).round() as i32;
    (scale(offset.0), scale(offset.1))
}
