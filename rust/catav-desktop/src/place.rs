//! Where the cat's window goes on screen, in the OS's pixels (y down): the bottom-right corner
//! of the primary display's work area (the display less its taskbar or panels), 16 points in
//! from both edges, as the Mac's `Placement.MARGIN`.

use catav_core::placement::Placement;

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
}

/// The margin between the cat and the work area's edges, in pixels at `scale`: 16 points.
pub fn margin(scale: f64) -> i32 {
    (Placement::MARGIN * scale).round() as i32
}

/// The window's top-left corner for a `size` (pixels) window in the bottom-right corner of
/// `work`, [`margin`] in from its right and bottom edges at `scale`. A window wider or taller
/// than the work area less its margins keeps to the work area's left or top edge.
pub fn corner_position(work: ScreenRect, size: (u32, u32), scale: f64) -> (i32, i32) {
    let m = i64::from(margin(scale));
    let x = (work.right() - i64::from(size.0) - m).max(i64::from(work.x));
    let y = (work.bottom() - i64::from(size.1) - m).max(i64::from(work.y));
    (x as i32, y as i32)
}

/// The work area of the display `monitor`: `workarea` (the window manager's, which may span
/// every display) where it meets the display, else the whole display.
pub fn work_area(monitor: ScreenRect, workarea: Option<ScreenRect>) -> ScreenRect {
    workarea
        .and_then(|w| w.intersection(&monitor))
        .unwrap_or(monitor)
}
