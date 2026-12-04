//! The cat window's pure parts, on any OS: the head and back in window pixels (the input
//! region), the corner it starts in, the frame's pixels in each OS's format, and the screenshot.

use catav_core::layout::CatLayout;
use catav_desktop::hit::{canvas_point, hit_region, takes_pointer};
use catav_desktop::pixels::{bgra_to_rgba, bounds, copy_argb, copy_bgra, damage_rects};
use catav_desktop::place::{Display, ScreenRect, margin, position, work_area};
use catav_desktop::png::{Shot, encode, unpremultiply};
use catav_draw::raster::{Damage, PixelRect};
use catav_shell::driver::Viewport;
use catav_shell::prefs::CatSize;
use tiny_skia::Pixmap;

/// The input region is the cat's head and back (`CatLayout::head_hit_rect`, `back_hit_rect`)
/// under the frames' own transform, rounded out: every canvas point of either is in it, and
/// the rest of the window (the keyboard, the paws, the empty corners) lets clicks through.
#[test]
fn hit_region_is_head_and_back() {
    let large = CatSize::Large.width();
    // 100 %: 240 × 206 px, the canvas at 1.2 px a unit, 0.4 rows cut at the top.
    let v = Viewport::new(large, 1.0).unwrap();
    assert_eq!((v.width, v.height), (240, 206));
    assert_eq!(
        hit_region(&v),
        [
            PixelRect::new(79, 30, 161, 108),
            PixelRect::new(74, 102, 166, 137)
        ]
    );
    // 125 %: 300 × 258 px, 1.5 px a unit, nothing cut.
    let v = Viewport::new(large, 1.25).unwrap();
    assert_eq!(
        hit_region(&v),
        [
            PixelRect::new(99, 39, 201, 135),
            PixelRect::new(93, 129, 207, 171)
        ]
    );

    let layout = CatLayout::standard();
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0] {
        for size in CatSize::ALL {
            let v = Viewport::new(size.width(), scale).unwrap();
            let rects = hit_region(&v);
            assert_eq!(rects.len(), 2);
            for r in &rects {
                assert!(r.x0 >= 0 && r.y0 >= 0, "{r:?}");
                assert!(r.x1 <= v.width as i32 && r.y1 <= v.height as i32, "{r:?}");
            }
            // Each window pixel, by its centre: it takes the pointer iff its canvas point is
            // on the head or back, give or take the pixel rounded out at their edges.
            let px = f64::from(v.base.sx);
            for y in 0..v.height {
                for x in 0..v.width {
                    let (wx, wy) = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                    let p = canvas_point(&v, wx, wy);
                    let near = |r: catav_core::geom::Rect, d: f64| {
                        p.x >= r.min_x() - d
                            && p.x <= r.max_x() + d
                            && p.y >= r.min_y() - d
                            && p.y <= r.max_y() + d
                    };
                    let on = near(layout.head_hit_rect, 0.0) || near(layout.back_hit_rect, 0.0);
                    let close = near(layout.head_hit_rect, 1.0 / px)
                        || near(layout.back_hit_rect, 1.0 / px);
                    let takes = takes_pointer(&rects, wx, wy);
                    assert!(!on || takes, "{size:?} {scale}: ({x}, {y}) is on the cat");
                    assert!(
                        !takes || close,
                        "{size:?} {scale}: ({x}, {y}) is off the cat"
                    );
                }
            }
        }
    }
    // The keyboard and the window's corners pass clicks through.
    let v = Viewport::new(large, 1.0).unwrap();
    let rects = hit_region(&v);
    for (x, y) in [
        (5.0, 5.0),
        (235.0, 5.0),
        (120.0, 180.0),
        (30.0, 150.0),
        (200.0, 200.0),
    ] {
        assert!(!takes_pointer(&rects, x, y), "({x}, {y})");
    }
    // The canvas point at a window pixel undoes the frames' transform.
    // (The canvas scale is the renderer's f32: within its precision.)
    let p = canvas_point(&v, 120.0, 86.0);
    assert!(
        (p.x - 100.0).abs() < 1e-4 && (p.y - 72.0).abs() < 1e-4,
        "{p:?}"
    );
}

/// The window starts in the bottom-right corner of the primary display's work area, 16 points
/// in from its right and bottom edges, at any scale and wherever the display sits.
#[test]
fn corner_position_with_margin() {
    assert_eq!(margin(1.0), 16);
    assert_eq!(margin(1.25), 20);
    assert_eq!(margin(1.5), 24);
    assert_eq!(margin(1.75), 28);
    assert_eq!(margin(2.0), 32);

    let large = |scale| {
        let v = Viewport::new(CatSize::Large.width(), scale).unwrap();
        (v.width, v.height)
    };
    // The default corner (no anchor) of a display whose work area is `work`, at `scale`.
    let corner_position = |work: ScreenRect, size: (u32, u32), scale: f64| {
        let display = Display {
            id: 1,
            frame: work,
            work,
            scale,
            primary: true,
        };
        position(&display, None, size)
    };
    // A 1920 × 1080 display with a 40 px taskbar at the bottom.
    let work = ScreenRect::new(0, 0, 1920, 1040);
    assert_eq!(corner_position(work, large(1.0), 1.0), (1664, 818));
    // At 150 %: 360 × 309 px, 24 px in.
    assert_eq!(large(1.5), (360, 309));
    assert_eq!(corner_position(work, large(1.5), 1.5), (1536, 707));
    // A primary display left of and above the origin, at 125 %.
    let work = ScreenRect::new(-1280, -200, 1280, 1024);
    assert_eq!(large(1.25), (300, 258));
    assert_eq!(corner_position(work, large(1.25), 1.25), (-320, 546));
    // A taskbar on the right or at the top moves the corner with the work area.
    let work = ScreenRect::new(0, 48, 1872, 1032);
    assert_eq!(corner_position(work, large(1.0), 1.0), (1616, 858));
    // A window too big for the work area keeps to its left and bottom edges (the core's
    // `Placement::clamp`, the Mac's: the keyboard and paws stay on screen).
    let work = ScreenRect::new(10, 20, 200, 100);
    assert_eq!(corner_position(work, large(1.0), 1.0), (10, 120 - 206));

    // The work area is the window manager's where it meets the display (it may span them
    // all), else the display.
    let monitor = ScreenRect::new(0, 0, 1920, 1080);
    let span = ScreenRect::new(0, 0, 3840, 1040);
    assert_eq!(
        work_area(monitor, Some(span)),
        ScreenRect::new(0, 0, 1920, 1040)
    );
    assert_eq!(work_area(monitor, None), monitor);
    let elsewhere = ScreenRect::new(1920, 0, 1920, 1080);
    assert_eq!(work_area(monitor, Some(elsewhere)), monitor);
    let second = ScreenRect::new(1920, 0, 2560, 1440);
    let panels = ScreenRect::new(0, 32, 4480, 1408);
    assert_eq!(
        work_area(second, Some(panels)),
        ScreenRect::new(1920, 32, 2560, 1408)
    );
}

/// A 4 × 3 frame whose pixels all differ.
fn frame() -> Pixmap {
    let mut p = Pixmap::new(4, 3).unwrap();
    for (i, px) in p.data_mut().chunks_exact_mut(4).enumerate() {
        let a = 40 + i as u8 * 15;
        px.copy_from_slice(&[a / 2, a / 3, a / 4, a]);
    }
    p
}

/// The damage becomes the rects to copy within the buffer, and Windows' one dirty rect; only
/// those pixels are copied, in each OS's order.
#[test]
fn damage_is_copied_in_each_os_format() {
    assert_eq!(damage_rects(&Damage::Empty, 4, 3), vec![]);
    assert_eq!(
        damage_rects(&Damage::Full, 4, 3),
        vec![PixelRect::new(0, 0, 4, 3)]
    );
    let rects = vec![PixelRect::new(-2, 1, 2, 2), PixelRect::new(3, 2, 9, 9)];
    let within = damage_rects(&Damage::Rects(rects), 4, 3);
    assert_eq!(
        within,
        vec![PixelRect::new(0, 1, 2, 2), PixelRect::new(3, 2, 4, 3)]
    );
    assert_eq!(bounds(&within), Some(PixelRect::new(0, 1, 4, 3)));
    assert_eq!(bounds(&[]), None);

    let f = frame();
    let src = f.data();
    // Windows: premultiplied BGRA, only the rects touched.
    let mut dib = vec![7u8; src.len()];
    for r in &within {
        copy_bgra(src, &mut dib, 4, *r);
    }
    // X11: premultiplied 0xAARRGGBB words.
    let mut words = vec![7u32; src.len() / 4];
    for r in &within {
        copy_argb(src, &mut words, 4, *r);
    }
    for y in 0..3 {
        for x in 0..4 {
            let i = (y * 4 + x) as usize;
            let s = &src[i * 4..i * 4 + 4];
            let damaged = takes_pointer(&within, f64::from(x) + 0.5, f64::from(y) + 0.5);
            if damaged {
                assert_eq!(&dib[i * 4..i * 4 + 4], &[s[2], s[1], s[0], s[3]]);
                let w = words[i];
                assert_eq!(
                    [(w >> 24) as u8, (w >> 16) as u8, (w >> 8) as u8, w as u8],
                    [s[3], s[0], s[1], s[2]]
                );
            } else {
                assert_eq!(
                    &dib[i * 4..i * 4 + 4],
                    &[7, 7, 7, 7],
                    "({x}, {y}) untouched"
                );
                assert_eq!(words[i], 7);
            }
        }
    }
    // A DIB or X11 image read back: BGRA to RGBA.
    let mut whole = vec![0u8; src.len()];
    copy_bgra(src, &mut whole, 4, PixelRect::new(0, 0, 4, 3));
    assert_eq!(bgra_to_rgba(&whole), src);
}

/// The screenshot is a PNG any decoder reads back to the window's pixels (straight alpha).
#[test]
fn screenshots_are_pngs_of_the_window() {
    let f = frame();
    let shot = Shot {
        width: 4,
        height: 3,
        rgba: f.data().to_vec(),
    };
    assert_eq!(shot.visible_pixels(), 12);
    let decoded = Pixmap::decode_png(&shot.to_png()).unwrap();
    assert_eq!((decoded.width(), decoded.height()), (4, 3));
    // tiny-skia premultiplies what it decodes: within a rounding step of the original.
    for (a, b) in decoded.data().iter().zip(f.data()) {
        assert!(a.abs_diff(*b) <= 1, "{a} vs {b}");
    }
    // Straight alpha: a premultiplied pixel at half alpha doubles its colour back.
    assert_eq!(unpremultiply(&[64, 32, 0, 128]), vec![128, 64, 0, 128]);
    assert_eq!(unpremultiply(&[0, 0, 0, 0]), vec![0, 0, 0, 0]);
    // A transparent window is an empty shot; a big one spans several stored blocks.
    let empty = Shot {
        width: 200,
        height: 200,
        rgba: vec![0; 200 * 200 * 4],
    };
    assert_eq!(empty.visible_pixels(), 0);
    let decoded = Pixmap::decode_png(&empty.to_png()).unwrap();
    assert!(decoded.data().iter().all(|&b| b == 0));
    assert!(encode(200, 200, &empty.rgba).len() > 160_000);
}
