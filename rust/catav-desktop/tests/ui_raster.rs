//! The windows' CPU raster (`ui::raster`, spike §1 and §8): a fixed egui scene, with text in
//! Latin, Cyrillic and Japanese, a checkbox, a combo, a slider and a rounded frame, painted at
//! 1×, 1.5× and 2× with the bundled fonts only, against golden PNGs in `tests/golden/ui/`. The
//! raster needs no GPU or window, so this runs on every OS; it guards egui's painting rules the
//! raster relies on (premultiplied gamma-space colours, meshes, texture deltas).
//!
//! `CATAV_RECORD_UI=1 cargo test -p catav-desktop --test ui_raster` records the PNGs again.

use catav_desktop::ui::fonts;
use catav_desktop::ui::raster::{Frame, Textures, blit, paint};
use catav_draw::raster::PixelRect;
use egui::{Color32, Pos2, RawInput, Rect, ViewportId, vec2};
use std::path::PathBuf;
use tiny_skia::{IntSize, Pixmap};

/// The scene's size in points.
const SIZE: (f32, f32) = (360.0, 280.0);

/// The scene: every kind of mesh the windows draw (text from all three bundled faces, a
/// checkbox's tick, a combo's arrow, a slider's handle, a rounded frame and its stroke).
fn scene(ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.heading("Catav Settings");
        ui.label("Typing along: “quotes”, café, 20 €");
        ui.label("Українська: «Ґанок», кіт друкує — №5, 20 ₴");
        ui.label("Keycaps: 英数 かな カナ ← ↑ → ↓");
        ui.separator();
        let mut on = true;
        ui.checkbox(&mut on, "Show typed characters above keys");
        let mut size = 2;
        egui::ComboBox::from_label("Size")
            .selected_text("Large")
            .show_ui(ui, |ui| {
                for (i, name) in ["Small", "Medium", "Large"].into_iter().enumerate() {
                    ui.selectable_value(&mut size, i, name);
                }
            });
        let mut volume = 0.4f32;
        ui.add(egui::Slider::new(&mut volume, 0.0..=1.0).text("Purr volume"));
        egui::Frame::group(ui.style())
            .corner_radius(10.0)
            .fill(Color32::from_rgb(0xF6, 0xE7, 0xB0))
            .show(ui, |ui| {
                ui.label("A rounded frame");
            });
    });
}

/// The scene painted at `ppp` pixels a point, light, as the windows paint it.
fn render(ppp: f32) -> Frame {
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(None));
    ctx.set_theme(egui::Theme::Light);
    let size = [(SIZE.0 * ppp).round() as u32, (SIZE.1 * ppp).round() as u32];
    let mut frame = Frame::new(size[0], size[1]);
    let mut textures = Textures::new();
    // A few frames, as a window's first paints: egui settles its layout (the combo's width) in
    // the first.
    for _ in 0..3 {
        let mut raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE.0, SIZE.1))),
            time: Some(0.0),
            ..RawInput::default()
        };
        raw.viewports
            .entry(ViewportId::ROOT)
            .or_default()
            .native_pixels_per_point = Some(ppp);
        let out = ctx.run_ui(raw, scene);
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        textures.set(&out.textures_delta);
        let clear = ctx.global_style().visuals.panel_fill;
        paint(
            &mut frame,
            size,
            out.pixels_per_point,
            &prims,
            &textures,
            clear,
        );
        textures.free(&out.textures_delta);
    }
    frame
}

fn golden(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden/ui")
        .join(name)
}

fn to_pixmap(frame: &Frame) -> Pixmap {
    let size = IntSize::from_wh(frame.width(), frame.height()).unwrap();
    Pixmap::from_vec(frame.data().to_vec(), size).unwrap()
}

/// The raster's pixels match the golden PNGs within 1/255 a channel on 99.9 % of the pixels
/// (GL and the CPU raster differ by at most that, spike §1); the frame is opaque.
#[test]
fn raster_matches_golden() {
    let record = std::env::var("CATAV_RECORD_UI").is_ok_and(|v| v == "1");
    for (ppp, name) in [
        (1.0, "scene-100.png"),
        (1.5, "scene-150.png"),
        (2.0, "scene-200.png"),
    ] {
        let frame = render(ppp);
        assert!(
            frame.data().chunks_exact(4).all(|p| p[3] == 255),
            "{name}: the frame isn't opaque"
        );
        let path = golden(name);
        if record {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            to_pixmap(&frame).save_png(&path).unwrap();
            continue;
        }
        let want = Pixmap::load_png(&path)
            .unwrap_or_else(|e| panic!("{}: {e} (record with CATAV_RECORD_UI=1)", path.display()));
        assert_eq!(
            (frame.width(), frame.height()),
            (want.width(), want.height()),
            "{name}"
        );
        let pixels = want.data().len() / 4;
        let mut off = 0;
        let mut worst = 0;
        for (a, b) in frame
            .data()
            .chunks_exact(4)
            .zip(want.data().chunks_exact(4))
        {
            let d = a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap();
            worst = worst.max(d);
            if d > 1 {
                off += 1;
            }
        }
        assert!(
            off * 1000 <= pixels,
            "{name}: {off} of {pixels} pixels differ by more than 1/255 (worst {worst}/255)"
        );
        // Text was drawn: the scene isn't just the panel's colour (a lost font atlas would be).
        let clear = frame.data()[..4].to_vec();
        let inked = frame
            .data()
            .chunks_exact(4)
            .filter(|p| p.iter().zip(&clear).any(|(a, b)| a.abs_diff(*b) > 64))
            .count();
        assert!(inked * 50 > pixels, "{name}: only {inked} pixels inked");
    }
}

/// A cat pane's pixels go straight into the frame (spike §8), clipped to the frame and to the
/// part asked for: that part takes the pane's pixels, and nothing outside it changes.
#[test]
fn blit_copies_a_pane_into_the_frame() {
    let mut frame = Frame::new(8, 6);
    let textures = Textures::new();
    paint(&mut frame, [8, 6], 1.0, &[], &textures, Color32::WHITE);
    assert!(frame.data().iter().all(|&v| v == 255));

    let mut pane = Pixmap::new(4, 4).unwrap();
    pane.fill(tiny_skia::Color::from_rgba8(10, 20, 30, 255));
    // Partly off the frame's right and bottom edges.
    blit(&mut frame, (6, 4), &pane, PixelRect::new(6, 4, 10, 8));
    let px = |frame: &Frame, x: u32, y: u32| {
        let i = ((y * 8 + x) * 4) as usize;
        frame.data()[i..i + 4].to_vec()
    };
    for y in 0..6 {
        for x in 0..8 {
            let inside = x >= 6 && y >= 4;
            let want = if inside {
                vec![10, 20, 30, 255]
            } else {
                vec![255; 4]
            };
            assert_eq!(px(&frame, x, y), want, "({x}, {y})");
        }
    }
    // Wholly off the frame: nothing.
    blit(
        &mut frame,
        (-10, -10),
        &pane,
        PixelRect::new(-10, -10, -2, -2),
    );
    assert_eq!(px(&frame, 0, 0), vec![255; 4]);
    // Its origin above the part shown (scrolled up): only that part, from the pane's own row.
    let mut pane = Pixmap::new(2, 4).unwrap();
    for (i, px) in pane.pixels_mut().iter_mut().enumerate() {
        let v = (i * 10) as u8;
        *px = tiny_skia::PremultipliedColorU8::from_rgba(v, v, v, 255).unwrap();
    }
    blit(&mut frame, (0, -2), &pane, PixelRect::new(0, 0, 8, 1));
    assert_eq!(px(&frame, 0, 0), vec![40, 40, 40, 255]);
    assert_eq!(px(&frame, 1, 0), vec![50, 50, 50, 255]);
    assert_eq!(px(&frame, 0, 1), vec![255; 4]);
}
