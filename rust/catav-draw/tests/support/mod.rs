//! The harness the Core Graphics comparisons share: references written by the oracle script
//! `tests/data/cg_refs.swift` (port-words: ok, a live script), renders made the way the oracle
//! makes them, and the parity check with its sheets (CG | Rust | difference ×4) under
//! `target/tmp/<suite>/`.
#![allow(dead_code)]

use catav_core::geom::Rect;
use catav_draw::display_list::{DisplayList, Node, NodeId};
use catav_draw::parity::{self, ParityResult};
use catav_draw::raster::{self, Cache, Fonts};
use std::path::PathBuf;
use tiny_skia::{Pixmap, Transform};

/// A file the oracle wrote, under `tests/data/cg/`.
pub fn data(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/cg")
        .join(name)
}

/// The oracle's `<name>.png` (a path under `tests/data/cg/`, without the extension).
pub fn reference(name: &str) -> Pixmap {
    Pixmap::load_png(data(&format!("{name}.png")))
        .expect("reference PNG (run the oracle script cg_refs.swift)")
}

/// The case names of the PNGs in `tests/data/cg/<dir>`, sorted.
pub fn references_in(dir: &str) -> Vec<String> {
    let mut found: Vec<String> = std::fs::read_dir(data(dir))
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().into_string().unwrap();
            name.strip_suffix(".png").map(str::to_string)
        })
        .collect();
    found.sort();
    found
}

/// The transform the oracle draws the canvas with: canvas units at scale `k`, 2 px per point,
/// no crop.
pub fn base(k: f64) -> Transform {
    let s = (2.0 * k) as f32;
    Transform::from_scale(s, s)
}

/// Renders `nodes` as the oracle does into a `width` × `height` pt image (2 px per point).
pub fn render_sized(
    k: f64,
    width: f64,
    height: f64,
    nodes: Vec<Node>,
    fonts: &dyn Fonts,
) -> Pixmap {
    let list = canvas(nodes);
    let mut target = Pixmap::new((width * 2.0) as u32, (height * 2.0) as u32).unwrap();
    raster::render(&list, &mut target, base(k), fonts, &mut Cache::new());
    target
}

/// The nodes under a canvas group, as the oracle's `canvas` layer holds its sublayers.
pub fn canvas(nodes: Vec<Node>) -> DisplayList {
    DisplayList {
        root: Node::group(NodeId::new("canvas"), nodes),
    }
}

/// A side-by-side sheet: CG | Rust | difference (×4, on black).
pub fn sheet(cg: &Pixmap, rust: &Pixmap) -> Pixmap {
    let (w, h) = (cg.width(), cg.height());
    let mut out = Pixmap::new(w * 3, h).unwrap();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize * 4;
            let (a, b) = (&cg.data()[i..i + 4], &rust.data()[i..i + 4]);
            let put = |out: &mut Pixmap, col: u32, px: [u8; 4]| {
                let j = (y * w * 3 + col * w + x) as usize * 4;
                out.data_mut()[j..j + 4].copy_from_slice(&px);
            };
            put(&mut out, 0, [a[0], a[1], a[2], a[3]]);
            put(&mut out, 1, [b[0], b[1], b[2], b[3]]);
            let d = |c: usize| (a[c].abs_diff(b[c]) as u32 * 4).min(255) as u8;
            put(
                &mut out,
                2,
                [d(0).max(d(3)), d(1).max(d(3)), d(2).max(d(3)), 255],
            );
        }
    }
    out
}

/// Holds `rust` to the parity metric against the reference `name`, ignoring `text_rects`
/// (pixels). Writes the render and the sheet to `target/tmp/<suite>/` and prints the numbers.
pub fn assert_parity(suite: &str, name: &str, rust: &Pixmap, text_rects: &[Rect]) -> ParityResult {
    let cg = reference(name);
    let result = parity::compare(&cg, rust, text_rects);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(suite);
    let file = name.replace('/', "_");
    std::fs::create_dir_all(&dir).unwrap();
    rust.save_png(dir.join(format!("{file}.rust.png"))).unwrap();
    sheet(&cg, rust)
        .save_png(dir.join(format!("{file}.sheet.png")))
        .unwrap();
    println!(
        "{name}: worst block {:.2}/255 at {:?}, mean {:.3}/255",
        result.worst_block, result.worst_at, result.mean
    );
    assert!(
        result.passes,
        "{name} misses the parity metric: worst block {:.2}/255 at {:?}, mean {:.3}/255",
        result.worst_block, result.worst_at, result.mean
    );
    result
}

/// The first node named `id` in `node`'s tree (depth first, masks not looked into).
pub fn find(node: &Node, id: NodeId) -> Option<&Node> {
    if node.id() == id {
        return Some(node);
    }
    match node {
        Node::Group { children, .. } => children.iter().find_map(|c| find(c, id)),
        _ => None,
    }
}

/// The chain of nodes from `node` down to the first node named `id` (both included).
pub fn path_to(node: &Node, id: NodeId) -> Option<Vec<&Node>> {
    if node.id() == id {
        return Some(vec![node]);
    }
    if let Node::Group { children, .. } = node {
        for c in children {
            if let Some(mut chain) = path_to(c, id) {
                chain.insert(0, node);
                return Some(chain);
            }
        }
    }
    None
}

/// Whether this Mac's SF and SF Rounded are the fonts the references were recorded from
/// (`cg/system_fonts.txt`: their unique identifiers). The advances, ink and shadows of text
/// depend on the font's exact version, which differs between macOS releases (and so between a
/// developer's Mac and a CI runner's). Where it differs, the test says so and returns.
#[cfg(target_os = "macos")]
pub fn recorded_fonts_present(test: &str) -> bool {
    let recorded = std::fs::read_to_string(data("system_fonts.txt")).expect("cg/system_fonts.txt");
    for line in recorded.lines().filter(|l| !l.starts_with('#')) {
        let (file, want) = line.split_once(' ').expect("`<file> <identifier>`");
        let have = std::fs::read(format!("/System/Library/Fonts/{file}"))
            .ok()
            .and_then(|bytes| {
                let face = ttf_parser::Face::parse(&bytes, 0).ok()?;
                face.names()
                    .into_iter()
                    .find(|n| n.name_id == 3)
                    .and_then(|n| n.to_string())
            });
        if have.as_deref() != Some(want) {
            println!(
                "{test}: skipped: the references come from {file} {want:?}, this Mac has {have:?}"
            );
            return false;
        }
    }
    true
}
