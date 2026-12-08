//! Where a window opens: centred on a display, or a popover next to the tray icon.

use crate::place::{Display, margin};
use crate::tray::Anchor;

/// Where a window of `size` points opens on `display`: centred on its work area at its scale,
/// its top-left corner on the work area when it is larger.
pub fn centred(display: &Display, size: (f32, f32)) -> (i32, i32) {
    let px = |v: f32| (f64::from(v) * display.scale).round() as i64;
    let work = display.work;
    let at = |start: i32, room: u32, length: i64| {
        (i64::from(start) + ((i64::from(room) - length) / 2).max(0)) as i32
    };
    (
        at(work.x, work.width, px(size.0)),
        at(work.y, work.height, px(size.1)),
    )
}

/// Where a popover of `size` points opens (its top-left corner), in the work area of the display
/// the tray icon is on:
/// - with the icon's `anchor`: centred on it, below it if it is in the upper half of the work
///   area (a top panel), above it otherwise (a taskbar), a few points off it; kept inside the
///   work area;
/// - without (a panel that gives no position): in the top-right corner of `near` (the cat's
///   display), `place::margin` from the edges, as the Mac's menu bar popover is at the right of
///   the bar; `None` if there is no display to say.
pub fn popover_origin(
    anchor: Option<Anchor>,
    size: (f32, f32),
    displays: &[Display],
    near: Option<&Display>,
) -> Option<(i32, i32)> {
    let on = anchor.and_then(|a| {
        let (cx, cy) = (
            i64::from(a.x) + i64::from(a.width) / 2,
            i64::from(a.y) + i64::from(a.height) / 2,
        );
        displays.iter().find(|d| d.frame.contains(cx, cy))
    });
    let display = on.or(near).or_else(|| displays.first())?;
    let px = |v: f32| (f64::from(v) * display.scale).round() as i64;
    let (w, h) = (px(size.0), px(size.1));
    let work = display.work;
    let (left, top) = (i64::from(work.x), i64::from(work.y));
    let (right, bottom) = (left + i64::from(work.width), top + i64::from(work.height));
    let (x, y) = match anchor.filter(|_| on.is_some()) {
        Some(a) => {
            let gap = px(6.0);
            let (a_x, a_y) = (i64::from(a.x), i64::from(a.y));
            let (a_w, a_h) = (i64::from(a.width), i64::from(a.height));
            let x = a_x + a_w / 2 - w / 2;
            let below = a_y + a_h / 2 < (top + bottom) / 2;
            let y = if below {
                a_y + a_h + gap
            } else {
                a_y - h - gap
            };
            (x, y)
        }
        None => {
            let margin = i64::from(margin(display.scale));
            (right - w - margin, top + margin)
        }
    };
    // Inside the work area; its top-left corner if the popover is larger.
    let inside = |v: i64, lo: i64, hi: i64, length: i64| v.min(hi - length).max(lo);
    Some((
        inside(x, left, right, w) as i32,
        inside(y, top, bottom, h) as i32,
    ))
}
