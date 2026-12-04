//! The PC keyboards' keycaps (phase 4a): every cap drawn with its label, the words (Ctrl, Win,
//! Alt, AltGr, Shift, Tab, Caps, Enter, Bksp) one size, and each fitting its key with room on
//! both sides. Measured in SF (the Mac's metrics, the widest of the faces the desktop may draw
//! with at these sizes: Segoe UI, Noto Sans and Verdana all run narrower), so macOS-only; the
//! sizes themselves are checked everywhere.

#![cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, unused_imports) // the SF-metric test is macOS-only
)]

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::keyboard::key_code::KeyRole;
use catav_core::keyboard::keyboard_geometry::{KeyboardGeometry, PhysicalLayout};
use catav_draw::display_list::{Node, TextRun};
#[cfg(target_os = "macos")]
use catav_draw::fonts::MacFonts;
#[cfg(target_os = "macos")]
use catav_draw::raster::Fonts;
use catav_draw::renderer::Renderer;
use catav_draw::theme::CatTheme;

/// Room a word leaves on each side of its key, in canvas units, at least.
const MARGIN: f32 = 0.6;

const PC: [PhysicalLayout; 2] = [PhysicalLayout::PcAnsi, PhysicalLayout::PcIso];

/// Every key label drawn, in the geometry's order.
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

#[test]
fn pc_words_are_one_size() {
    for layout in PC {
        let g = KeyboardGeometry::make(layout);
        let runs = labels(layout);
        assert_eq!(runs.len(), g.keys.len(), "{layout:?}: a label per cap");
        for (key, run) in g.keys.iter().zip(&runs) {
            let expected = match key.role {
                KeyRole::Space => "",
                KeyRole::Character => run.text.as_str(),
                _ => key.symbol.unwrap(),
            };
            assert_eq!(run.text, expected, "{layout:?} {:?}", key.code);
            let (size, weight) = match run.text.chars().count() {
                0 => (3.4, 0.3),
                1 if run.text.chars().all(char::is_alphanumeric) => (4.6, 0.3),
                1 => (3.4, 0.3),
                _ => (3.0, 0.23),
            };
            assert_eq!(
                (run.size, run.weight),
                (size, weight),
                "{layout:?} {}",
                run.text
            );
        }
    }
    // The Mac's labels keep their sizes: "fn" 3.4 pt, letters 4.6, glyphs 3.4.
    for layout in [
        PhysicalLayout::Ansi,
        PhysicalLayout::Iso,
        PhysicalLayout::Jis,
    ] {
        for run in labels(layout) {
            let size = match run.text.as_str() {
                t if t.chars().count() == 1 && t.chars().all(char::is_alphanumeric) => 4.6,
                _ => 3.4,
            };
            assert_eq!(run.size, size, "{layout:?} {}", run.text);
        }
    }
}

#[test]
#[cfg(target_os = "macos")]
fn pc_words_fit_their_keys() {
    let fonts = MacFonts::load().expect("SF in /System/Library/Fonts");
    let mut tightest = (f32::INFINITY, String::new());
    for layout in PC {
        for run in labels(layout) {
            if run.text.chars().count() < 2 {
                continue;
            }
            let room = (run.frame.width() as f32 - fonts.line_width(&run)) / 2.0;
            assert!(
                room >= MARGIN,
                "{layout:?} {:?}: {room:.2} units each side",
                run.text
            );
            if room < tightest.0 {
                tightest = (room, format!("{layout:?} {}", run.text));
            }
        }
    }
    // ISO's Enter, on its one-unit-wide key, is the tightest.
    assert_eq!(tightest.1, "PcIso Enter");
}
