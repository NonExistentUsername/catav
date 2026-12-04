//! Where the cat's window goes (Task 10): the core's `Placement` (y up, the Mac's) at the edge of
//! the OS's y-down pixels, the anchor remembered for the display it was put down on, by a display
//! id that survives restarts, and the corner kept through a scale change.

use catav_core::geom::Vector;
use catav_core::placement::ScreenCorner;
use catav_desktop::place::{
    Display, GRIP_LINGERS, Keeper, Placing, ScreenRect, display_id, display_of, flip, gripped,
    position, rescale_offset, settle, target_display, unflip,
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

/// The window manager moves the window by itself (X11: the window rescued off an unplugged
/// display, placed when it is mapped again, held to its rules): that isn't the person putting the
/// cat down. Only a move made while the person grips the cat (a button and Alt held over it: the
/// window manager's own Alt-drag) is, once it rests for a second; a move by itself has the cat's corner put back (at most every
/// 2 s, three times in a row), and the anchor stays. So a display unplugged and plugged in again
/// has the cat back in its corner of that display.
#[test]
fn window_manager_moves_keep_the_anchor() {
    let displays = two_displays();
    let (a, b) = (displays[0], displays[1]);
    let (size_a, size_b) = (large(a.scale), large(b.scale));
    // Put down near the second display's top-left.
    let mut keeper = Keeper::new(None, None, displays.clone());
    let at = ScreenRect::new(b.work.x + 60, b.work.y + 90, size_b.0, size_b.1);
    assert_eq!(keeper.put_down(at), Some(at));
    let anchor = keeper.anchor().unwrap();
    assert_eq!((anchor.display_id, keeper.preferred()), (b.id, Some(b.id)));
    let home = keeper.position(size_b).unwrap();
    assert_eq!(home, (at.x, at.y));

    // Moved by the window manager alone: the corner put back at the next tick; no anchor.
    keeper.moved(1.0, false);
    assert!(!keeper.being_moved());
    assert_eq!(keeper.tick(1.5, size_b), Placing::MoveTo(home.0, home.1));
    assert_eq!(keeper.anchor(), Some(anchor));
    // A button held without Alt (the person busy elsewhere): not a grip, not theirs either.
    keeper.moved(5.0, gripped(true, false, None, 5.0));
    assert!(!keeper.being_moved());

    // The second display unplugged; the window manager rescues the window (no grip), and within
    // the quiet second after the change even a grip doesn't count.
    assert!(keeper.set_displays(vec![a], 10.0));
    keeper.moved(10.2, false);
    keeper.moved(10.3, true);
    assert!(!keeper.being_moved());
    // The anchor's corner on the primary (60 and 90 px at 150 % are 40 and 60 points).
    let on_a = keeper.position(size_a).unwrap();
    assert_eq!(on_a, (a.work.x + 40, a.work.y + 60));
    assert_eq!(keeper.tick(10.5, size_a), Placing::MoveTo(on_a.0, on_a.1));
    for t in [11.0, 11.5, 12.5, 15.0, 20.0] {
        assert_ne!(keeper.tick(t, size_a), Placing::PutDown);
    }
    assert_eq!(
        keeper.anchor(),
        Some(anchor),
        "the unplugged display's anchor is kept"
    );
    // Plugged in again: back in its corner of that display.
    assert!(keeper.set_displays(displays.clone(), 30.0));
    assert!(!keeper.set_displays(displays.clone(), 31.0), "no change");
    assert_eq!(keeper.target().unwrap().id, b.id);
    assert_eq!(keeper.position(size_b), Some(home));

    // The person drags it with the window manager's Alt-drag: once it has rested a second it is
    // put down where it is, and remembered there (a move without the grip during it is part of
    // it).
    keeper.moved(40.0, true);
    assert!(keeper.being_moved());
    keeper.moved(40.4, false);
    assert_eq!(keeper.tick(40.9, size_b), Placing::Stay);
    assert_eq!(keeper.tick(41.5, size_b), Placing::PutDown);
    let dropped = ScreenRect::new(a.work.x + 100, a.work.y + 200, size_a.0, size_a.1);
    assert_eq!(keeper.put_down(dropped), Some(dropped));
    assert_eq!(keeper.anchor().unwrap().display_id, a.id);
    assert!(!keeper.being_moved());

    // Shown again: the window manager placing the mapped window isn't the person's move.
    keeper.shown(50.0);
    keeper.moved(50.3, true);
    assert!(!keeper.being_moved());

    // A window manager that keeps moving it: the corner put back every 2 s at most, three times,
    // then it is left where the window manager wants it.
    let mut puts = 0;
    for i in 0..20 {
        let t = 60.0 + f64::from(i) * 0.5;
        keeper.moved(t, false);
        if let Placing::MoveTo(..) = keeper.tick(t + 0.1, size_a) {
            puts += 1;
        }
    }
    assert_eq!(puts, 3);
    assert_eq!(keeper.anchor().unwrap().display_id, a.id);

    // Our own Alt-drag: its moves are the drag's, and its end puts the cat down.
    keeper.drag_began();
    assert!(keeper.being_moved());
    keeper.moved(80.0, false);
    assert_eq!(keeper.tick(80.5, size_a), Placing::Stay);
    assert_eq!(keeper.put_down(at), Some(at));
    assert_eq!(keeper.anchor(), Some(anchor));
    assert!(!keeper.being_moved());
}

/// The grip: a button and Alt held as the window manager's move comes, or seen held over the cat
/// by the frames' pointer poll just before (window managers such as openbox tell the window where
/// it went only once the button is up).
#[test]
fn the_grip_is_held_or_just_seen() {
    assert!(gripped(true, true, None, 3.0));
    assert!(!gripped(true, false, None, 3.0));
    assert!(!gripped(false, true, None, 3.0));
    assert!(gripped(false, false, Some(2.9), 3.0));
    assert!(gripped(false, true, Some(3.0 - GRIP_LINGERS + 0.01), 3.0));
    assert!(!gripped(false, true, Some(3.0 - GRIP_LINGERS - 0.01), 3.0));
    // A grip seen "later" (a clock that went back) doesn't count.
    assert!(!gripped(false, false, Some(4.0), 3.0));
}
