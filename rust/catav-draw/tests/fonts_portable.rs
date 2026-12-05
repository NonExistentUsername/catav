//! The fonts the desktop draws with (phase 4a), checked on every OS: the bundled Noto Sans
//! subset alone and as the per-glyph fallback under a system face, the Windows and Linux
//! loaders, and the pop-up bubble's measurement with whichever source loads.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::geom::Rect;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_draw::animations::BubbleSpec;
use catav_draw::color::RGBA;
use catav_draw::display_list::{Align, FontKind, Node, NodeId, TextRun};
use catav_draw::fonts::{BundledFonts, DesktopFonts, LinuxFonts, MacFonts, WindowsFonts};
use catav_draw::raster::Fonts;
use catav_draw::renderer::Renderer;
use catav_draw::theme::CatTheme;
use std::path::PathBuf;
use std::sync::Arc;

fn run(text: &str, font: FontKind, size: f32, weight: f32) -> TextRun {
    TextRun {
        id: NodeId::new("label"),
        text: text.into(),
        font,
        size,
        weight,
        color: RGBA::gray(0.0, 1.0),
        frame: Rect::new(0.0, 0.0, 40.0, 10.0),
        align: Align::Center,
        upright: true,
    }
}

/// Every key label a layout draws.
fn labels(layout: PhysicalLayout) -> Vec<TextRun> {
    fn walk(node: &Node, out: &mut Vec<TextRun>) {
        match node {
            Node::Group { children, .. } => children.iter().for_each(|c| walk(c, out)),
            Node::Text(run) if run.id.0 == "keyLabel" => out.push(run.clone()),
            _ => {}
        }
    }
    let r = Renderer::new(
        CatTheme::INK,
        KeyboardGeometry::make(layout),
        &BehaviorCatalog::standard(),
    );
    let mut out = vec![];
    walk(&r.display_list().root, &mut out);
    out
}

/// The run draws no `.notdef`: every glyph is a real one with a width, and every character but
/// a space has an outline.
fn assert_drawn(fonts: &DesktopFonts, r: &TextRun) {
    let line = fonts.line(r);
    assert_eq!(line.glyphs.len(), r.text.chars().count(), "{:?}", r.text);
    for (g, c) in line.glyphs.iter().zip(r.text.chars()) {
        assert_ne!(g.id, 0, "{:?}: {c:?} is .notdef", r.text);
        assert!(g.advance > 0.0, "{:?}: {c:?} has no width", r.text);
    }
    let inked = r.text.chars().filter(|c| !c.is_whitespace()).count();
    assert_eq!(fonts.glyph_paths(r).len(), inked, "{:?}", r.text);
    assert!(line.width > 0.0 && line.ascent > 0.0 && line.descent > 0.0);
    assert_eq!(fonts.line_width(r), line.width);
}

/// The bundled assets, read from the crate (`assets/fonts/`).
fn asset(name: &str) -> Vec<u8> {
    std::fs::read(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("assets/fonts")
            .join(name),
    )
    .unwrap()
}

/// A fresh, empty folder for a case under the test target's temp dir.
fn folder(case: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("fonts_portable")
        .join(case);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const LATIN_AND_CYRILLIC: [&str; 12] = [
    "Shift",
    "AltGr",
    "Bksp",
    "Hello, world!",
    "ÄÖÜß éàç ñ",
    "Zażółć gęślą jaźń",
    "ȘșȚț Ővő",
    "Привіт, Ґанок! Їжак є",
    "Съешь ещё этих булок",
    "€ № ₴ £ ¥",
    "— “quotes” ‘x’ … •",
    "`~!@#$%^&*()_+-=[]{};:'\"\\|,.<>/?",
];

#[test]
fn bundled_shapes_latin_and_cyrillic() {
    let fonts = BundledFonts::load();
    for (font, size, weight) in [
        (FontKind::System, 3.0, 0.23),
        (FontKind::System, 4.6, 0.3),
        (FontKind::Rounded, 9.5, BubbleSpec::WEIGHT),
        (FontKind::Rounded, 8.0, 0.3),
    ] {
        for text in LATIN_AND_CYRILLIC {
            let r = run(text, font, size, weight);
            assert_drawn(&fonts, &r);
            // All from Noto Sans itself, none from the fallback.
            assert!(
                fonts.line(&r).glyphs.iter().all(|g| !g.fallback),
                "{text:?}"
            );
        }
    }
}

/// Weights go through the face's `wght` axis, and off the Mac `Rounded` is the same face a
/// step heavier: a bolder line is a wider one in Noto Sans.
#[test]
fn weights_follow_the_wght_axis_and_rounded_is_heavier() {
    let fonts = BundledFonts::load();
    let width = |font, weight| fonts.line_width(&run("Shift Enter", font, 10.0, weight));
    assert!(width(FontKind::System, 0.0) < width(FontKind::System, 0.23));
    assert!(width(FontKind::System, 0.23) < width(FontKind::System, 0.3));
    assert!(width(FontKind::System, 0.3) < width(FontKind::System, 0.4));
    assert!(width(FontKind::System, 0.3) < width(FontKind::Rounded, 0.3));
    assert_eq!(width(FontKind::Rounded, 0.3), width(FontKind::System, 0.4));
}

/// The phase 2/3b carry: JIS "英数" and "かな" drew `.notdef`. The bundled Noto Sans JP subset
/// draws them, and "カナ".
#[test]
fn jis_labels_have_glyphs() {
    let fonts = BundledFonts::load();
    let cjk: Vec<TextRun> = labels(PhysicalLayout::Jis)
        .into_iter()
        .filter(|r| r.text.chars().any(|c| c as u32 >= 0x3000))
        .collect();
    let texts: Vec<&str> = cjk.iter().map(|r| r.text.as_str()).collect();
    assert_eq!(texts, ["英数", "かな"]);
    for r in &cjk {
        assert_drawn(&fonts, r);
    }
    let mut kana = cjk[1].clone();
    kana.text = "カナ".into();
    assert_drawn(&fonts, &kana);
}

/// Every label on the PC keyboards draws: the words, the characters and the arrows (Noto Sans
/// lacks ← ↑ → ↓; the Japanese subset carries them).
#[test]
fn pc_labels_have_glyphs() {
    let fonts = BundledFonts::load();
    for layout in [PhysicalLayout::PcAnsi, PhysicalLayout::PcIso] {
        for r in labels(layout) {
            if !r.text.is_empty() {
                assert_drawn(&fonts, &r);
            }
        }
    }
}

#[test]
fn fallback_fills_missing_glyphs() {
    // Alone: Noto Sans has no kana or arrows, Noto Sans JP fills them in.
    let fonts = BundledFonts::load();
    let r = run("Aかな→", FontKind::System, 4.6, 0.3);
    assert_drawn(&fonts, &r);
    let from: Vec<bool> = fonts.line(&r).glyphs.iter().map(|g| g.fallback).collect();
    assert_eq!(from, [false, true, true, true]);

    // Under a system face that has no Latin or Cyrillic (the Japanese subset posing as Segoe
    // UI), the bundled Noto Sans draws them.
    let dir = folder("no_latin");
    std::fs::write(dir.join("segoeui.ttf"), asset("NotoSansJP-JIS.ttf")).unwrap();
    let fonts = WindowsFonts::load_from(&dir).expect("a face in segoeui.ttf");
    let r = run("かA Ґ", FontKind::System, 4.6, 0.3);
    assert_drawn(&fonts, &r);
    let from: Vec<bool> = fonts.line(&r).glyphs.iter().map(|g| g.fallback).collect();
    // The space too: the Japanese subset has none.
    assert_eq!(from, [false, true, true, true]);
}

#[test]
fn bubble_width_is_positive_with_any_source() {
    // As the renderer takes them (`Renderer::set_fonts`): shared across threads.
    let mut sources: Vec<(&str, Arc<dyn Fonts + Send + Sync>)> =
        vec![("bundled", Arc::new(BundledFonts::load()))];
    if let Some(f) = WindowsFonts::load() {
        sources.push(("Windows", Arc::new(f)));
    }
    if let Some(f) = LinuxFonts::load() {
        sources.push(("fontconfig", Arc::new(f)));
    }
    if let Some(f) = MacFonts::load() {
        sources.push(("Mac", Arc::new(f)));
    }
    let key = Rect::new(40.0, 30.0, 9.66, 6.0);
    for (name, fonts) in &sources {
        let mut renderer = Renderer::new(
            CatTheme::INK,
            KeyboardGeometry::make(PhysicalLayout::PcAnsi),
            &BehaviorCatalog::standard(),
        );
        renderer.set_fonts(fonts.clone());
        for text in ["W", "hello", "Привіт", "かな", "→"] {
            let spec = BubbleSpec::new(
                text.into(),
                key,
                1.0,
                fonts.as_ref(),
                RGBA::gray(1.0, 1.0),
                RGBA::gray(0.0, 1.0),
            );
            let measured = fonts.line_width(&run(text, FontKind::Rounded, 9.5, BubbleSpec::WEIGHT));
            assert!(measured > 0.0, "{name} {text:?}: {measured}");
            // Wider than the square pill an unmeasured bubble gets.
            assert!(spec.width > spec.height, "{name} {text:?}: {spec:?}");
            assert_eq!(spec.width, measured as f64 + 10.0, "{name} {text:?}");
        }
    }
}

#[test]
fn windows_loader_prefers_segoe_ui_variable() {
    let dir = folder("variable");
    std::fs::write(dir.join("SegUIVar.ttf"), asset("NotoSans-Subset.ttf")).unwrap();
    // A static face that lacks Latin: picked, it would draw "A" from the fallback.
    std::fs::write(dir.join("segoeui.ttf"), asset("NotoSansJP-JIS.ttf")).unwrap();
    let fonts = WindowsFonts::load_from(&dir).expect("SegUIVar.ttf");
    let line = fonts.line(&run("A", FontKind::System, 4.6, 0.3));
    assert!(!line.glyphs[0].fallback);
}

#[test]
fn windows_loader_needs_segoe_ui() {
    assert!(WindowsFonts::load_from(&folder("empty")).is_none());
    let dir = folder("not_a_font");
    std::fs::write(dir.join("segoeui.ttf"), b"not a font").unwrap();
    assert!(WindowsFonts::load_from(&dir).is_none());
}

/// The font file `fc-match` names for `pattern`, if it runs and names one that parses.
fn fc_match_face(pattern: &str) -> Option<String> {
    let out = std::process::Command::new("fc-match")
        .args(["-f", "%{file}", pattern])
        .output()
        .ok()?;
    let file = String::from_utf8(out.stdout).ok()?;
    let data = std::fs::read(&file).ok()?;
    ttf_parser::Face::parse(&data, 0).ok()?;
    Some(file)
}

/// With fontconfig installed, its UI font loads and draws Latin (from it or the fallback);
/// without it (a bare container), there is no system font and the bundled one draws alone.
#[test]
fn linux_loader_follows_fc_match() {
    let named = fc_match_face("system-ui").or_else(|| fc_match_face("sans-serif"));
    match LinuxFonts::load() {
        Some(fonts) => {
            assert!(named.is_some());
            assert_drawn(&fonts, &run("Shift", FontKind::System, 4.6, 0.3));
        }
        None => assert_eq!(named, None, "fc-match names a face that didn't load"),
    }
}

/// The bundled faces' bytes are the app's (egui draws its windows' text with them), and so is
/// the system face's, as the loader mapped it: the face it picked, never a bundled one.
#[test]
fn the_faces_bytes_are_shared() {
    use catav_draw::fonts::{BUNDLED_JIS, BUNDLED_LATIN};
    let (latin, jis) = (asset("NotoSans-Subset.ttf"), asset("NotoSansJP-JIS.ttf"));
    assert_eq!(BUNDLED_LATIN, &latin[..]);
    assert_eq!(BUNDLED_JIS, &jis[..]);
    assert_eq!(BundledFonts::load().source().system_face(), None);

    let dir = folder("shared_variable");
    std::fs::write(dir.join("SegUIVar.ttf"), &latin).unwrap();
    let fonts = WindowsFonts::load_from(&dir).expect("SegUIVar.ttf");
    assert_eq!(fonts.source().system_face(), Some((&latin[..], 0)));

    // Static faces: the regular one (here the Japanese subset in segoeui.ttf, regular 400; the
    // Latin subset at its default 400 posing as the others).
    let dir = folder("shared_static");
    std::fs::write(dir.join("segoeui.ttf"), &jis).unwrap();
    std::fs::write(dir.join("seguisb.ttf"), &latin).unwrap();
    let fonts = WindowsFonts::load_from(&dir).expect("segoeui.ttf");
    assert_eq!(fonts.source().system_face(), Some((&jis[..], 0)));
}
