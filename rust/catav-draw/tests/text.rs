//! Text checked against CoreText and `CATextLayer`.
//!
//! The oracle script `tests/data/cg_refs.swift` (port-words: ok, a live script) dumps CoreText's
//! metrics for the key-label, pop-up and Zzz fonts into `tests/data/cg/text_metrics.txt` (weights,
//! optical sizes, ascents, and every glyph's advance in a set of strings), and renders labels laid
//! out as the app lays them out (`upright`, centered) into `tests/data/cg/text/<case>.png`. Text is
//! excluded from the parity metric, so these hold the layout instead: advances within 0.05 canvas
//! units, and each label's ink within 0.25 units of where `CATextLayer` puts it.

#![cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, unused_imports) // the SF-metric tests are macOS-only
)]

mod support;

use catav_core::geom::Rect;
use catav_draw::color::RGBA;
use catav_draw::display_list::{Align, FontKind, Node, NodeId, TextRun, make_translation};
use catav_draw::fonts;
#[cfg(target_os = "macos")]
use catav_draw::fonts::MacFonts;
use catav_draw::raster::Fonts;
use support::{base, canvas, data, references_in, render_sized};
use tiny_skia::{Pixmap, Transform};

#[cfg(target_os = "macos")]
fn mac() -> MacFonts {
    MacFonts::load().expect("SF and SF Rounded in /System/Library/Fonts")
}

fn run(text: &str, font: FontKind, size: f64, weight: f64, frame: Rect) -> TextRun {
    TextRun {
        id: NodeId::new("label"),
        text: text.into(),
        font,
        size: size as f32,
        weight: weight as f32,
        color: RGBA::gray(0.0, 1.0),
        frame,
        align: Align::Center,
        upright: true,
    }
}

// MARK: - text_metrics.txt

struct Block {
    name: String,
    font: FontKind,
    size: f64,
    weight: f64,
    ascent: f64,
    descent: f64,
    runs: Vec<CtRun>,
}

struct CtRun {
    text: String,
    width: f64,
    ns_width: f64,
    /// (font, glyph id, advance)
    glyphs: Vec<(String, u16, f64)>,
}

struct Metrics {
    /// (NSFont.Weight, SF's wght, SF Rounded's wght)
    weights: Vec<(f64, f64, f64)>,
    /// (size, SF's opsz)
    opsz: Vec<(f64, f64)>,
    blocks: Vec<Block>,
}

fn metrics() -> Metrics {
    let text = std::fs::read_to_string(data("text_metrics.txt")).unwrap();
    let mut m = Metrics {
        weights: Vec::new(),
        opsz: Vec::new(),
        blocks: Vec::new(),
    };
    let num = |s: &str| s.parse::<f64>().unwrap();
    for l in text.lines() {
        let l = l.split(" #").next().unwrap();
        let v: Vec<&str> = l.split(' ').collect();
        match v[0] {
            "weight" => m.weights.push((num(v[1]), num(v[2]), num(v[3]))),
            "opsz" => m.opsz.push((num(v[1]), num(v[2]))),
            "=" => m.blocks.push(Block {
                name: v[1].into(),
                font: if v[2] == "rounded" {
                    FontKind::Rounded
                } else {
                    FontKind::System
                },
                size: num(v[3]),
                weight: num(v[4]),
                ascent: 0.0,
                descent: 0.0,
                runs: Vec::new(),
            }),
            "font" => {
                let b = m.blocks.last_mut().unwrap();
                b.ascent = num(v[3]);
                b.descent = num(v[5]);
            }
            "run" => {
                let parts: Vec<&str> = l.split(" | ").collect();
                let head: Vec<&str> = parts[0].split(' ').collect();
                let text = head[1]
                    .split(',')
                    .map(|h| char::from_u32(u32::from_str_radix(h, 16).unwrap()).unwrap())
                    .collect();
                let glyphs = parts[1..]
                    .iter()
                    .map(|g| {
                        let g: Vec<&str> = g.split(' ').collect();
                        (g[0].to_string(), g[1].parse().unwrap(), num(g[2]))
                    })
                    .collect();
                m.blocks.last_mut().unwrap().runs.push(CtRun {
                    text,
                    width: num(head[3]),
                    ns_width: num(head[5]),
                    glyphs,
                });
            }
            _ => {}
        }
    }
    m
}

/// The fonts CoreText names for SF and SF Rounded instances.
fn is_primary(name: &str) -> bool {
    name.starts_with(".SFNS") || name.starts_with(".AppleSystemUIFontRounded")
}

#[test]
fn weights_and_optical_sizes_match_core_text() {
    let m = metrics();
    assert_eq!(m.weights.len(), 9);
    for (w, system, rounded) in m.weights {
        let s = fonts::wght_for(FontKind::System, w as f32);
        let r = fonts::wght_for(FontKind::Rounded, w as f32);
        assert!(
            (s as f64 - system).abs() < 0.01,
            "SF at {w}: {s}, CT {system}"
        );
        assert!(
            (r as f64 - rounded).abs() < 0.01,
            "Rounded at {w}: {r}, CT {rounded}"
        );
    }
    assert!(!m.opsz.is_empty());
    for (size, opsz) in m.opsz {
        assert_eq!(fonts::opsz_for(size as f32) as f64, opsz, "size {size}");
    }
}

/// Every glyph's advance (its width, SF's tracking at that size, and kerning with the next)
/// within 0.05 canvas units of CoreText's, from the same font (or the same fallback), with the
/// same glyph; ascent and descent, and the line widths `NSString.size` gives the pop-up.
#[test]
#[cfg(target_os = "macos")]
fn advances_match_core_text() {
    if !support::recorded_fonts_present("advances_match_core_text") {
        return;
    }
    let fonts = mac();
    let m = metrics();
    let mut worst: f64 = 0.0;
    let mut glyphs = 0;
    for b in &m.blocks {
        assert!(!b.runs.is_empty(), "{}", b.name);
        for ct in &b.runs {
            let r = run(
                &ct.text,
                b.font,
                b.size,
                b.weight,
                Rect::new(0.0, 0.0, 40.0, 10.0),
            );
            let line = fonts.line(&r);
            assert!(
                (line.ascent as f64 - b.ascent).abs() < 1e-3,
                "{} ascent",
                b.name
            );
            assert!(
                (line.descent as f64 - b.descent).abs() < 1e-3,
                "{} descent",
                b.name
            );
            let ours: Vec<_> = line.glyphs.iter().collect();
            assert_eq!(ours.len(), ct.glyphs.len(), "{} {:?}", b.name, ct.text);
            for (g, (font, id, advance)) in ours.iter().zip(&ct.glyphs) {
                let what = format!("{} {:?} glyph {id} ({font})", b.name, ct.text);
                assert_eq!(g.id, *id, "{what}");
                assert_eq!(g.fallback, !is_primary(font), "{what}");
                let d = (g.advance as f64 - advance).abs();
                worst = catav_core::math::max(worst, d);
                glyphs += 1;
                assert!(d <= 0.05, "{what}: advance {}, CT {advance}", g.advance);
            }
            for want in [ct.width, ct.ns_width] {
                assert!(
                    (line.width as f64 - want).abs() <= 0.05,
                    "{} {:?}: width {}, CT {want}",
                    b.name,
                    ct.text,
                    line.width
                );
            }
            assert_eq!(fonts.line_width(&r), line.width);
        }
    }
    println!("{glyphs} glyphs, worst advance error {worst:.5} canvas units");
}

// MARK: - Labels

/// The ANSI keyboard's key pitch on the canvas.
fn key_cap() -> Rect {
    let w = 156.0 / 14.5;
    Rect::new(10.0, 12.0, w, w * 0.62).inset_by(0.55, 0.45)
}

/// A key label's frame (`KeyboardLayers.layoutLabels`).
fn key_frame(size: f64) -> Rect {
    let cap = key_cap();
    Rect::new(
        cap.min_x(),
        cap.mid_y() - size * 0.62,
        cap.width(),
        size * 1.3,
    )
}

/// The oracle's label cases: (name, k, run).
fn labels() -> Vec<(&'static str, f64, TextRun)> {
    let popup_small = 9.0 / 0.7;
    vec![
        (
            "key_A",
            1.2,
            run("A", FontKind::System, 4.6, 0.3, key_frame(4.6)),
        ),
        (
            "key_cmd",
            1.2,
            run("⌘", FontKind::System, 3.4, 0.3, key_frame(3.4)),
        ),
        (
            "key_word",
            1.6,
            run("Esc", FontKind::System, 3.4, 0.23, key_frame(3.4)),
        ),
        (
            "popup_W",
            0.7,
            run(
                "W",
                FontKind::Rounded,
                popup_small,
                0.4,
                Rect::new(8.0, 20.0, 30.0, popup_small * 1.25),
            ),
        ),
        (
            "popup_hello",
            1.2,
            run(
                "hello",
                FontKind::Rounded,
                9.5,
                0.4,
                Rect::new(4.0, 12.0, 32.0, 9.5 * 1.25),
            ),
        ),
        (
            "zzz",
            1.2,
            run(
                "z",
                FontKind::Rounded,
                8.0,
                0.3,
                Rect::new(12.0, 10.0, 12.0, 8.0 * 1.3),
            ),
        ),
    ]
}

/// Alpha-weighted ink centroid in canvas units, total ink, and the inked pixels' bounds.
fn ink(p: &Pixmap, k: f64) -> ((f64, f64), f64, (u32, u32, u32, u32)) {
    let (mut sx, mut sy, mut sa) = (0.0, 0.0, 0.0);
    let mut bounds = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..p.height() {
        for x in 0..p.width() {
            let a = p.pixel(x, y).unwrap().alpha() as f64;
            if a > 0.0 {
                sx += a * (x as f64 + 0.5);
                sy += a * (y as f64 + 0.5);
                sa += a;
                bounds = (
                    bounds.0.min(x),
                    bounds.1.min(y),
                    bounds.2.max(x + 1),
                    bounds.3.max(y + 1),
                );
            }
        }
    }
    let s = 2.0 * k;
    ((sx / sa / s, sy / sa / s), sa / 255.0, bounds)
}

#[test]
fn every_label_reference_has_a_case() {
    let mut names: Vec<String> = labels().iter().map(|(n, ..)| n.to_string()).collect();
    names.sort();
    assert_eq!(references_in("text"), names);
}

/// A centered, upright `CATextLayer` puts its first baseline `ascent` below the frame's top and
/// centers the line's width (tracking included) in the frame: the ink lands within 0.25 units.
#[test]
#[cfg(target_os = "macos")]
fn centered_upright_labels_land_where_core_text_puts_them() {
    if !support::recorded_fonts_present("centered_upright_labels_land_where_core_text_puts_them") {
        return;
    }
    let fonts = mac();
    for (name, k, r) in labels() {
        let rust = render_sized(k, 48.0, 48.0, vec![Node::Text(r)], &fonts);
        let cg = support::reference(&format!("text/{name}"));
        let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("text");
        std::fs::create_dir_all(&dir).unwrap();
        support::sheet(&cg, &rust)
            .save_png(dir.join(format!("{name}.sheet.png")))
            .unwrap();
        let ((cx, cy), cg_ink, cg_box) = ink(&cg, k);
        let ((rx, ry), rust_ink, rust_box) = ink(&rust, k);
        println!(
            "{name}: Δx {:+.3} Δy {:+.3} units, ink {:.1} vs CG {:.1}, box {rust_box:?} vs CG {cg_box:?}",
            rx - cx,
            ry - cy,
            rust_ink,
            cg_ink
        );
        assert!(
            (rx - cx).abs() <= 0.25 && (ry - cy).abs() <= 0.25,
            "{name}: ink centroid ({rx:.3}, {ry:.3}), CG ({cx:.3}, {cy:.3})"
        );
        // The same glyphs at the same weight: ink within a tenth.
        assert!(
            (rust_ink / cg_ink - 1.0).abs() <= 0.1,
            "{name}: ink {rust_ink:.1}, CG {cg_ink:.1}"
        );
    }
}

/// Without `upright` the layer isn't flipped, so in the y-down canvas the run reads upside down:
/// the same ink mirrored about the frame's middle row.
#[test]
#[cfg(target_os = "macos")]
fn a_run_that_is_not_upright_is_mirrored_about_its_frame() {
    let fonts = mac();
    let mut r = run("A", FontKind::System, 4.6, 0.3, key_frame(4.6));
    let up = fonts.glyph_paths(&r);
    r.upright = false;
    let down = fonts.glyph_paths(&r);
    assert_eq!(up.len(), 1);
    assert_eq!(down.len(), 1);
    let mid = r.frame.mid_y() as f32;
    for (a, b) in up.iter().zip(&down) {
        let (a, b) = (a.bounds(), b.bounds());
        assert!((a.left() - b.left()).abs() < 1e-4);
        assert!(
            (a.top() - (2.0 * mid - b.bottom())).abs() < 1e-4,
            "{a:?} {b:?}"
        );
    }
}

/// Text rects for the parity mask: each visible run's frame through its groups' transforms and
/// the base, in pixels. Runs under a zero opacity draw nothing and aren't masked, nor are empty
/// ones.
#[test]
fn text_rects_follow_transforms_and_skip_hidden_runs() {
    let frame = Rect::new(3.0, 4.0, 10.0, 5.0);
    let label = |text: &str| Node::Text(run(text, FontKind::System, 4.6, 0.3, frame));
    let list = canvas(vec![
        Node::group(NodeId::new("moved"), vec![label("A")])
            .with_transform(make_translation(10.0, 20.0)),
        Node::group(NodeId::new("hidden"), vec![label("B")]).with_opacity(0.0),
        label(""),
        label("C"),
    ]);
    let rects = list.text_rects(base(1.2));
    assert_eq!(rects.len(), 2, "{rects:?}");
    let near = |a: Rect, b: Rect| {
        (a.min_x() - b.min_x()).abs() < 1e-4
            && (a.min_y() - b.min_y()).abs() < 1e-4
            && (a.width() - b.width()).abs() < 1e-4
            && (a.height() - b.height()).abs() < 1e-4
    };
    assert!(
        near(rects[0], Rect::new(31.2, 57.6, 24.0, 12.0)),
        "{rects:?}"
    );
    assert!(near(rects[1], Rect::new(7.2, 9.6, 24.0, 12.0)), "{rects:?}");
    // A rotated group: the rect bounds the turned frame.
    let turned = canvas(vec![
        Node::group(NodeId::new("turned"), vec![label("D")])
            .with_transform(Transform::from_rotate(90.0)),
    ]);
    let r = turned.text_rects(Transform::identity());
    assert!(near(r[0], Rect::new(-9.0, 3.0, 5.0, 10.0)), "{r:?}");
}
