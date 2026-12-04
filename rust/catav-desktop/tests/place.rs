//! Where the cat's window goes (Task 10): the core's `Placement` (y up, the Mac's) at the edge of
//! the OS's y-down pixels, the anchor remembered for the display it was put down on, by a display
//! id that survives restarts, and the corner kept through a scale change.

use catav_core::geom::Vector;
use catav_core::placement::ScreenCorner;
use catav_desktop::place::{
    Display, ScreenRect, display_id, display_of, flip, position, rescale_offset, settle,
    target_display, unflip,
};
use catav_shell::driver::Viewport;
use catav_shell::prefs::{AppPrefs, CatSize};

/// The Large cat's window at `scale`, in pixels.
fn large(scale: f64) -> (u32, u32) {
    let v = Viewport::new(CatSize::Large.width(), scale).unwrap();
    (v.width, v.height)
}

/// A laptop at 100 % (primary, a 40 px taskbar at the bottom) and a 2560 × 1440 display at
/// 150 % to its right, its top 200 px higher, with a 48 px panel at the top.
fn two_displays() -> Vec<Display> {
    vec![
        Display {
            id: display_id("\\\\.\\DISPLAY1"),
            frame: ScreenRect::new(0, 0, 1920, 1080),
            work: ScreenRect::new(0, 0, 1920, 1040),
            scale: 1.0,
            primary: true,
        },
        Display {
            id: display_id("\\\\.\\DISPLAY2"),
            frame: ScreenRect::new(1920, -200, 2560, 1440),
            work: ScreenRect::new(1920, -152, 2560, 1392),
            scale: 1.5,
            primary: false,
        },
    ]
}

/// The y axis is flipped at the edge: a window put down in a corner of a y-down work area is
/// anchored to that corner (the core's names, y up), its offset in points, and placed back
/// there, for each corner and for a work area anywhere on the desktop.
#[test]
fn y_flip_keeps_the_corner() {
    // The flip is its own inverse, and y-down's bottom is y-up's bottom.
    let r = ScreenRect::new(-1280, -200, 1280, 1024);
    assert_eq!(unflip(&flip(r)), r);
    let f = flip(ScreenRect::new(0, 0, 1920, 1040));
    assert_eq!((f.min_y(), f.max_y()), (-1040.0, 0.0));

    for display in two_displays() {
        let size = large(display.scale);
        let (w, h) = (size.0 as i32, size.1 as i32);
        let work = display.work;
        let (left, top) = (work.x + 30, work.y + 40);
        let right = work.x + work.width as i32 - 30 - w;
        let bottom = work.y + work.height as i32 - 40 - h;
        for (x, y, corner) in [
            (left, top, ScreenCorner::TopLeft),
            (right, top, ScreenCorner::TopRight),
            (left, bottom, ScreenCorner::BottomLeft),
            (right, bottom, ScreenCorner::BottomRight),
        ] {
            let window = ScreenRect::new(x, y, size.0, size.1);
            let (kept, anchor) = settle(&two_displays(), window).unwrap();
            assert_eq!(kept, window, "inside the work area: not moved");
            assert_eq!(anchor.display_id, display.id);
            assert_eq!(anchor.corner, corner, "{window:?}");
            // 30 and 40 pixels in, in the display's points.
            let points = Vector::new(30.0 / display.scale, 40.0 / display.scale);
            assert!((anchor.offset.dx - points.dx).abs() < 1e-9, "{anchor:?}");
            assert!((anchor.offset.dy - points.dy).abs() < 1e-9, "{anchor:?}");
            assert_eq!(position(&display, Some(&anchor), size), (x, y));
        }
        // No anchor: the bottom-right corner, 16 points in, as the Mac's default.
        let m = (16.0 * display.scale) as i32;
        assert_eq!(
            position(&display, None, size),
            (
                work.x + work.width as i32 - m - w,
                work.y + work.height as i32 - m - h
            )
        );
    }
}

/// The anchor is the display's it was put down on: through the preferences' JSON (the
/// `catav.anchor` and `catav.displayID` keys) it brings the cat back to the same pixel on that
/// display, wherever the displays are now and whichever is first; at a new scale the offset
/// keeps its points. With that display gone the cat goes to the same corner of the primary.
#[test]
fn anchor_round_trips_per_display() {
    let displays = two_displays();
    for (i, display) in displays.iter().enumerate() {
        let size = large(display.scale);
        // Put down near the top-left of the display (an Alt-drag's end).
        let at = ScreenRect::new(display.work.x + 60, display.work.y + 90, size.0, size.1);
        let (_, anchor) = settle(&displays, at).unwrap();
        let prefs = AppPrefs {
            anchor: Some(anchor),
            display_id: Some(anchor.display_id),
            ..AppPrefs::desktop()
        };
        let read = AppPrefs::from_json(&prefs.to_json(), AppPrefs::desktop());
        assert_eq!(read, prefs);

        // The displays listed the other way round: the same display, the same pixel.
        let reordered: Vec<Display> = displays.iter().rev().copied().collect();
        let target = target_display(&reordered, read.anchor.as_ref(), read.display_id).unwrap();
        assert_eq!(target.id, display.id, "display {i}");
        // The anchor's display first, whatever the preferred one says.
        let other = displays[1 - i].id;
        let anchored = target_display(&reordered, read.anchor.as_ref(), Some(other)).unwrap();
        assert_eq!(anchored.id, display.id, "display {i}");
        assert_eq!(
            position(target, read.anchor.as_ref(), size),
            (at.x, at.y),
            "display {i}"
        );

        // The display at 200 % now: the offset is the same in points.
        let mut scaled = *display;
        scaled.scale = 2.0;
        let expected = (
            display.work.x + (60.0 / display.scale * 2.0).round() as i32,
            display.work.y + (90.0 / display.scale * 2.0).round() as i32,
        );
        assert_eq!(
            position(&scaled, read.anchor.as_ref(), large(2.0)),
            expected
        );
    }

    // The second display unplugged: its anchor puts the cat in the same corner of the primary.
    let second = &displays[1];
    let size = large(second.scale);
    let at = ScreenRect::new(second.work.x + 60, second.work.y + 90, size.0, size.1);
    let (_, anchor) = settle(&displays, at).unwrap();
    let only_primary = vec![displays[0]];
    let target = target_display(&only_primary, Some(&anchor), Some(anchor.display_id)).unwrap();
    assert!(target.primary);
    assert_eq!(position(target, Some(&anchor), large(1.0)), (40, 60));

    // No anchor: the preferred display, else the primary, else the lowest id.
    assert_eq!(
        target_display(&displays, None, Some(second.id)).unwrap().id,
        second.id
    );
    assert!(
        target_display(&displays, None, Some(12345))
            .unwrap()
            .primary
    );
    let no_primary: Vec<Display> = displays
        .iter()
        .cloned()
        .map(|mut d| {
            d.primary = false;
            d
        })
        .collect();
    let lowest = displays.iter().map(|d| d.id).min().unwrap();
    assert_eq!(target_display(&no_primary, None, None).unwrap().id, lowest);
    assert!(target_display(&[], None, None).is_none());
}

/// A display's id is a hash of the OS's name for it (Windows' monitor device name, X11's RandR
/// output name): the same name, the same id, across runs; different names, different ids.
#[test]
fn display_ids_are_stable() {
    assert_eq!(display_id("HDMI-1"), display_id("HDMI-1"));
    assert_ne!(display_id("HDMI-1"), display_id("HDMI-2"));
    assert_ne!(display_id("\\\\.\\DISPLAY1"), display_id("\\\\.\\DISPLAY2"));
    // FNV-1a, 32 bits: fixed values, so a stored anchor finds its display after an update.
    assert_eq!(display_id(""), 0x811c_9dc5);
    assert_eq!(display_id("eDP-1"), display_id("eDP-1"));
    assert_eq!(display_id("a"), 0xe40c_292c);
}

/// A window put down partly off its display is moved inside the work area (the least move) and
/// anchored there; one put down across two displays belongs to the one its centre is on, and
/// one in the gap between displays to the one it overlaps most, else the primary.
#[test]
fn settle_keeps_the_cat_on_its_display() {
    let displays = two_displays();
    let size = large(1.0);
    // Past the primary's bottom-left corner (into the taskbar).
    let off = ScreenRect::new(-50, 1000, size.0, size.1);
    let (kept, anchor) = settle(&displays, off).unwrap();
    assert_eq!(
        kept,
        ScreenRect::new(0, 1040 - size.1 as i32, size.0, size.1)
    );
    assert_eq!(anchor.corner, ScreenCorner::BottomLeft);
    assert_eq!(anchor.offset, Vector::new(0.0, 0.0));

    // Its centre on the second display.
    let across = ScreenRect::new(1920 - 100, 300, size.0, size.1);
    assert_eq!(display_of(&displays, across).unwrap().id, displays[1].id);
    let (kept, anchor) = settle(&displays, across).unwrap();
    assert_eq!(kept.x, 1920);
    assert_eq!(anchor.display_id, displays[1].id);

    // Below both, its centre on neither: the primary's corner overlaps it most.
    let below = ScreenRect::new(1700, 1050, size.0, size.1);
    assert_eq!(display_of(&displays, below).unwrap().id, displays[0].id);
    let mut wide = displays.clone();
    wide[1].frame = ScreenRect::new(1920, -200, 2560, 1300);
    let below = ScreenRect::new(1880, 1060, size.0, size.1);
    assert_eq!(display_of(&wide, below).unwrap().id, displays[1].id);
    // Nowhere near either: the primary.
    let far = ScreenRect::new(9000, 9000, size.0, size.1);
    assert!(display_of(&displays, far).unwrap().primary);
    assert!(settle(&[], far).is_none());
}

/// Task 6's carry: a scale change while the cat is dragged rescales the pointer's offset from
/// the window's corner, so the cat stays under the pointer at its new size; and the corner is
/// computed for the window's final size after a scale change at start-up.
#[test]
fn scale_changes_keep_the_corner_and_the_grip() {
    assert_eq!(rescale_offset((120, 60), 1.0, 1.5), (180, 90));
    assert_eq!(rescale_offset((180, 90), 1.5, 1.0), (120, 60));
    assert_eq!(rescale_offset((7, 9), 1.0, 1.0), (7, 9));
    // A scale that isn't one keeps the offset.
    assert_eq!(rescale_offset((7, 9), 0.0, 2.0), (7, 9));
    assert_eq!(rescale_offset((7, 9), 1.0, f64::NAN), (7, 9));

    // Started at the primary's 100 %, the window found itself at 150 %: placed again for the
    // size it has now, its bottom-right corner is where the default puts it, 24 px in.
    let mut display = two_displays()[0];
    let before = position(&display, None, large(1.0));
    display.scale = 1.5;
    let after = position(&display, None, large(1.5));
    let (w, h) = large(1.5);
    assert_ne!(before, after);
    assert_eq!(after, (1920 - 24 - w as i32, 1040 - 24 - h as i32));
}
