//! The rasterizer and the path construction checked against Core Graphics.
//!
//! The oracle script `tests/data/cg_refs.swift` (port-words: ok, a live script) renders every case
//! below with `CALayer.render(in:)` (64 × 64 px, scale 2, sRGB, premultiplied, as the reference
//! raster does) into `tests/data/cg/<case>.png`, and dumps the elements of CG's paths into
//! `tests/data/cg/paths.txt`. Each test builds the same layers as display-list nodes, renders them
//! at the same transform and holds them to the parity metric. The renders and diffs are written to
//! `target/tmp/primitives/` for a look.
//!
//! Also pinned here: `render(in:)` honours group opacity and ignores `zPosition`.

use catav_core::geom::{Point, Rect};
use catav_draw::color::RGBA;
use catav_draw::display_list::{
    Mask, Node, NodeId, Paint, Stroke, concat, make_scale, make_translation,
};
use catav_draw::parity::ParityResult;
use catav_draw::path::{self, Affine, MutablePath, PathElement, union_outline};
use std::f64::consts::PI;
use tiny_skia::{Path, Pixmap, Transform};

// MARK: - Harness

/// `CATransform3DMakeRotation(angle, 0, 0, 1)`: +x turns toward +y.
fn make_rotation(angle: f64) -> Transform {
    let (s, c) = (angle.sin() as f32, angle.cos() as f32);
    Transform::from_row(c, s, -s, c, 0.0, 0.0)
}

mod support;

use catav_draw::fonts::NoText;
use support::{data, reference};

const ID: NodeId = NodeId::new("case");

/// Renders `nodes` as the oracle does: canvas units at scale `k`, 2 px per point, no crop.
fn render(k: f64, nodes: Vec<Node>) -> Pixmap {
    support::render_sized(k, 32.0, 32.0, nodes, &NoText)
}

fn assert_matches(name: &str, k: f64, nodes: Vec<Node>) -> ParityResult {
    support::assert_parity("primitives", name, &render(k, nodes), &[])
}

// MARK: - Building blocks, as the oracle builds its layers

fn rgb(hex: u32) -> RGBA {
    RGBA::hex(hex, 1.0)
}

fn rgba(hex: u32, alpha: f64) -> RGBA {
    RGBA::hex(hex, alpha)
}

const FUR: u32 = 0xE8A04C;
const INK: u32 = 0x2B2118;

fn solid(c: RGBA) -> Option<Paint> {
    Some(Paint::Solid(c))
}

fn line(c: RGBA, width: f32) -> Option<Stroke> {
    Some(Stroke {
        width,
        color: c,
        dash: None,
    })
}

fn dashed(c: RGBA, width: f32, dash: &[f32]) -> Option<Stroke> {
    Some(Stroke {
        width,
        color: c,
        dash: Some(dash.to_vec()),
    })
}

fn shape(p: Path, fill: Option<Paint>, stroke: Option<Stroke>) -> Node {
    Node::shape(ID, p, fill, stroke)
}

fn group(children: Vec<Node>) -> Node {
    Node::group(ID, children)
}

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> Path {
    path::ellipse_in(Rect::new(cx - rx, cy - ry, 2.0 * rx, 2.0 * ry)).unwrap()
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
    path::rect(Rect::new(x, y, w, h)).unwrap()
}

fn lines(points: &[Point], close: bool) -> Path {
    let mut p = MutablePath::new();
    p.add_lines(points);
    if close {
        p.close_subpath();
    }
    p.path().unwrap()
}

/// A canvas-size `CAGradientLayer`.
fn gradient(
    frame: Rect,
    start: Point,
    end: Point,
    colors: &[RGBA],
    locations: Option<&[f32]>,
) -> Node {
    let paint = Paint::linear(start, end, colors, locations, frame);
    shape(path::rect(frame).unwrap(), Some(paint), None)
}

const CANVAS: Rect = Rect {
    origin: Point { x: 0.0, y: 0.0 },
    size: catav_core::geom::Size {
        width: 200.0,
        height: 172.0,
    },
};

/// `LayerKit.rotation(angle, about:)`.
fn rotation(angle: f64, about: Point) -> Transform {
    let t = concat(make_translation(-about.x, -about.y), make_rotation(angle));
    concat(t, make_translation(about.x, about.y))
}

/// `LayerKit.scale(sx, sy, about:)`.
fn scale(sx: f64, sy: f64, about: Point) -> Transform {
    let t = concat(make_translation(-about.x, -about.y), make_scale(sx, sy));
    concat(t, make_translation(about.x, about.y))
}

/// The open mouth of `CatRenderer.apply` (four `addArc(tangent1End:…)`), at `cx`, `top`.
fn mouth(mo: f64, cx: f64, top: f64) -> MutablePath {
    let a = 3.0 + 4.0 * mo;
    let b = 2.0 + 2.4 * mo;
    let hgt = 1.5 + 8.5 * mo;
    let r = catav_core::math::min(2.5, hgt / 2.5);
    let tl = pt(cx - a, top);
    let tr = pt(cx + a, top);
    let br = pt(cx + b, top + hgt);
    let bl = pt(cx - b, top + hgt);
    let mut m = MutablePath::new();
    m.move_to(pt(cx, top));
    m.add_arc_tangent(tr, br, r);
    m.add_arc_tangent(br, bl, r);
    m.add_arc_tangent(bl, tl, r);
    m.add_arc_tangent(tl, tr, r);
    m.close_subpath();
    m
}

const BOWL_RIM: Rect = Rect {
    origin: Point { x: 2.5, y: 4.2 },
    size: catav_core::geom::Size {
        width: 21.3,
        height: 7.4,
    },
};

/// The food bowl's rim highlight: a unit arc under a non-uniform scale.
fn rim_arc(rim: Rect) -> MutablePath {
    let mut rl = MutablePath::new();
    rl.add_arc(
        pt(rim.mid_x(), rim.mid_y()),
        1.0,
        PI * 1.05,
        PI * 1.6,
        false,
    );
    let t = Affine::translation(rim.mid_x(), rim.mid_y())
        .scaled_by(rim.width() / 2.0, rim.height() / 2.0)
        .translated_by(-rim.mid_x(), -rim.mid_y());
    rl.copy_using(&t)
}

fn long_arc() -> MutablePath {
    let mut p = MutablePath::new();
    p.add_arc(pt(13.0, 21.0), 5.0, 0.2, 2.6, true);
    p
}

fn direction_mix() -> MutablePath {
    let mut p = MutablePath::new();
    p.add_ellipse(Rect::new(3.1, 3.3, 16.4, 12.2));
    p.add_rounded_rect(Rect::new(10.2, 8.4, 14.5, 13.1), 3.0, 2.2);
    p.add_rect(Rect::new(15.3, 1.6, 8.2, 9.4));
    p.add_arc(pt(8.1, 19.2), 5.3, 0.0, 2.0 * PI, false);
    p
}

/// `CatRenderer.headPath`: the head ellipse ∪ two mirrored cheek tufts.
fn head_parts() -> (Path, Path) {
    let head = ellipse(100.0, 62.0, 32.0, 27.0);
    let mut tufts = MutablePath::new();
    for s in [-1.0, 1.0] {
        tufts.move_to(pt(100.0 + s * 29.5, 66.0));
        tufts.add_line(pt(100.0 + s * 35.0, 72.5));
        tufts.add_line(pt(100.0 + s * 30.6, 73.2));
        tufts.add_line(pt(100.0 + s * 32.6, 77.6));
        tufts.add_line(pt(100.0 + s * 26.0, 79.0));
        tufts.close_subpath();
    }
    (head, tufts.path().unwrap())
}

/// `LayerKit.mitten`, then `limb.union(mitten)`.
fn mitten_edge() -> path::Union {
    let len = (0.3f64 * 0.3 + 1.0).sqrt();
    let u = pt(0.3 / len, -1.0 / len);
    let c = pt(13.0, 12.0);
    let (rx, ry) = (7.0, 6.0);
    let angle = u.y.atan2(u.x) - PI / 2.0;
    let t = Affine::translation(c.x, c.y).rotated(angle);
    let mut base = MutablePath::new();
    base.add_ellipse(Rect::new(-rx, -ry, 2.0 * rx, 2.0 * ry));
    let base = base.copy_using(&t);
    let v = pt(-u.y, u.x);
    let mut toes = MutablePath::new();
    for (dv, du) in [(-0.55, 0.62), (0.0, 0.80), (0.55, 0.62)] {
        let tc = pt(
            c.x + v.x * (dv * rx) + u.x * (du * ry),
            c.y + v.y * (dv * rx) + u.y * (du * ry),
        );
        toes.add_ellipse(Rect::new(
            tc.x - 0.34 * rx,
            tc.y - 0.34 * rx,
            2.0 * (0.34 * rx),
            2.0 * (0.34 * rx),
        ));
    }
    let mitten = union_outline(&base.path().unwrap(), &toes.path().unwrap()).unwrap();
    let limb = lines(
        &[
            pt(9.0, 30.0),
            pt(11.5, 16.0),
            pt(15.5, 16.5),
            pt(19.0, 30.0),
        ],
        true,
    );
    union_outline(&limb, mitten.path()).unwrap()
}

/// Every PNG the oracle writes, each held to the metric by a test below.
const CASES: [&str; 26] = [
    "ellipse",
    "rounded_rect",
    "direction_mix",
    "union_ellipses",
    "arct_mouth",
    "arc_scaled",
    "stroke_thin",
    "stroke_hairline_small",
    "stroke_hairline_large",
    "stroke_thin_props_small",
    "stroke_thin_props_large",
    "stroke_long_polylines",
    "stroke_thin_nonuniform",
    "stroke_wide_edges",
    "dash",
    "gradient_diagonal",
    "gradient_alpha4",
    "mask_stroked",
    "mask_nested",
    "group_opacity",
    "zposition",
    "transform_concat",
    "union_head",
    "union_head_left",
    "union_mitten",
    "gray_swatch",
];

#[test]
fn every_reference_has_a_case() {
    let found = support::references_in("");
    let mut cases: Vec<String> = CASES.iter().map(|c| c.to_string()).collect();
    cases.sort();
    assert_eq!(found, cases);
    // Each name appears here and again in the test that renders it.
    let source = include_str!("primitives.rs");
    for c in CASES {
        let quoted = format!("\"{c}\"");
        assert!(
            source.matches(quoted.as_str()).count() >= 2,
            "{c} has no test"
        );
    }
}

// MARK: - Paths: CG's elements, point for point

/// `paths.txt`: case name → elements.
fn cg_paths() -> Vec<(String, Vec<PathElement>)> {
    let text = std::fs::read_to_string(data("paths.txt")).unwrap();
    let mut out: Vec<(String, Vec<PathElement>)> = Vec::new();
    for l in text.lines() {
        if l.starts_with('#') || l.is_empty() {
            continue;
        }
        if let Some(name) = l.strip_prefix("= ") {
            out.push((name.to_string(), Vec::new()));
            continue;
        }
        let mut it = l.split(' ');
        let kind = it.next().unwrap();
        let v: Vec<f64> = it.map(|s| s.parse().unwrap()).collect();
        let p = |i: usize| pt(v[2 * i], v[2 * i + 1]);
        let e = match kind {
            "M" => PathElement::MoveTo(p(0)),
            "L" => PathElement::LineTo(p(0)),
            "Q" => PathElement::QuadCurveTo(p(0), p(1)),
            "C" => PathElement::CurveTo(p(0), p(1), p(2)),
            "Z" => PathElement::CloseSubpath,
            _ => panic!("unknown element {l}"),
        };
        out.last_mut().unwrap().1.push(e);
    }
    out
}

fn points(e: &PathElement) -> (u8, Vec<Point>) {
    match *e {
        PathElement::MoveTo(a) => (0, vec![a]),
        PathElement::LineTo(a) => (1, vec![a]),
        PathElement::QuadCurveTo(a, b) => (2, vec![a, b]),
        PathElement::CurveTo(a, b, c) => (3, vec![a, b, c]),
        PathElement::CloseSubpath => (4, vec![]),
    }
}

/// Same elements, same order, every coordinate within 1e-9 (κ variants differ by more than 1e-4).
fn assert_same_elements(name: &str, cg: &[PathElement], ours: &[PathElement]) {
    assert_eq!(
        cg.len(),
        ours.len(),
        "{name}: element count\n cg {cg:?}\n us {ours:?}"
    );
    for (i, (a, b)) in cg.iter().zip(ours).enumerate() {
        let (ka, pa) = points(a);
        let (kb, pb) = points(b);
        assert_eq!(ka, kb, "{name}: element {i} kind: cg {a:?}, us {b:?}");
        for (p, q) in pa.iter().zip(&pb) {
            assert!(
                (p.x - q.x).abs() < 1e-9 && (p.y - q.y).abs() < 1e-9,
                "{name}: element {i}: cg {a:?}, us {b:?}"
            );
        }
    }
}

#[test]
fn paths_match_core_graphics_point_for_point() {
    let mut ours: Vec<(&str, MutablePath)> = Vec::new();
    let mut e = MutablePath::new();
    e.add_ellipse(Rect::new(3.1, 4.2, 20.6, 14.3));
    ours.push(("ellipse_in", e.clone()));
    ours.push(("add_ellipse", e));
    let mut e = MutablePath::new();
    e.add_ellipse(Rect::new(-7.0, -6.0, 14.0, 12.0));
    ours.push((
        "ellipse_in_transformed",
        e.copy_using(&Affine::translation(13.0, 12.0).rotated(0.4)),
    ));
    let mut r = MutablePath::new();
    r.add_rounded_rect(Rect::new(2.7, 3.4, 20.6, 14.3), 5.5, 3.1);
    ours.push(("rounded_rect", r));
    let mut r = MutablePath::new();
    r.add_rounded_rect(Rect::new(5.2, 19.1, 9.3, 5.8), 1.7, 1.5);
    ours.push(("add_rounded_rect", r));
    let mut r = MutablePath::new();
    r.add_rect(Rect::new(15.3, 1.6, 8.2, 9.4));
    ours.push(("rect", r));
    let arcs: [(&str, Point, f64, f64, f64, bool); 3] = [
        ("arc_full", pt(8.1, 19.2), 5.3, 0.0, 2.0 * PI, false),
        ("arc_ccw", pt(10.0, 10.0), 5.0, 0.3, 2.9, false),
        ("arc_cw", pt(10.0, 10.0), 5.0, 0.3, 2.9, true),
    ];
    for (name, c, radius, start, end, cw) in arcs {
        let mut a = MutablePath::new();
        a.add_arc(c, radius, start, end, cw);
        ours.push((name, a));
    }
    let mut a = MutablePath::new();
    a.move_to(pt(1.0, 2.0));
    a.add_arc(pt(10.0, 10.0), 4.0, 4.0, 0.5, false);
    ours.push(("arc_after_move", a));
    for (name, start, end, cw) in [
        ("arc_over_ccw", 0.0, 7.0, false),
        ("arc_over_cw", 0.5, 7.5, true),
        ("arc_under_ccw", 0.5, -7.0, false),
        ("arc_under_cw", 0.0, -7.0, true),
        ("arc_zero", 1.0, 1.0, false),
        ("arc_half", 0.0, PI, false),
    ] {
        let mut a = MutablePath::new();
        a.add_arc(pt(10.0, 10.0), 5.0, start, end, cw);
        ours.push((name, a));
    }
    ours.push(("arc_long_cw", long_arc()));
    ours.push(("direction_mix", direction_mix()));
    ours.push(("arc_scaled", rim_arc(BOWL_RIM)));
    ours.push(("arct_mouth_08", mouth(0.8, 13.1, 2.3)));
    ours.push(("arct_mouth_03", mouth(0.3, 13.4, 18.6)));

    let cg = cg_paths();
    for (name, p) in &ours {
        let (_, elements) = cg
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("{name} missing from paths.txt"));
        assert_same_elements(name, elements, p.elements());
    }
    // The CG unions are dumped for the record (they keep curves); every other case is checked.
    let checked = ours.len() + 2;
    assert_eq!(cg.len(), checked, "a paths.txt case has no check");
}

#[test]
fn shape_helpers_are_the_mutable_path_constructions() {
    let r = Rect::new(3.1, 4.2, 20.6, 14.3);
    let mut e = MutablePath::new();
    e.add_ellipse(r);
    assert_eq!(path::ellipse_in(r), e.path());
    let mut rr = MutablePath::new();
    rr.add_rounded_rect(r, 5.5, 3.1);
    assert_eq!(path::rounded_rect(r, 5.5, 3.1), rr.path());
    let mut a = MutablePath::new();
    a.add_arc(pt(10.0, 10.0), 5.0, 0.3, 2.9, true);
    assert_eq!(path::arc(pt(10.0, 10.0), 5.0, 0.3, 2.9, true), a.path());
    let mut q = MutablePath::new();
    q.add_rect(r);
    assert_eq!(path::rect(r), q.path());
}

#[test]
fn concat_applies_a_then_b() {
    // CATransform3DConcat(a, b): a first. Translate then scale moves (0, 0) to (2, 0).
    let t = concat(make_translation(1.0, 0.0), make_scale(2.0, 2.0));
    let mut p = [tiny_skia::Point::from_xy(0.0, 0.0)];
    t.map_points(&mut p);
    assert_eq!((p[0].x, p[0].y), (2.0, 0.0));
    // CATransform3DMakeRotation(π/2) turns +x into +y.
    let mut q = [tiny_skia::Point::from_xy(1.0, 0.0)];
    make_rotation(PI / 2.0).map_points(&mut q);
    assert!(q[0].x.abs() < 1e-6 && (q[0].y - 1.0).abs() < 1e-6);
}

// MARK: - Rendered cases

#[test]
fn ellipse_filled_and_stroked() {
    assert_matches(
        "ellipse",
        1.2,
        vec![shape(
            ellipse(13.3, 12.1, 9.6, 6.7),
            solid(rgb(FUR)),
            line(rgb(INK), 0.9),
        )],
    );
}

#[test]
fn rounded_rect_with_unequal_radii() {
    assert_matches(
        "rounded_rect",
        1.2,
        vec![
            shape(
                path::rounded_rect(Rect::new(2.7, 3.4, 20.6, 14.3), 5.5, 3.1).unwrap(),
                solid(rgb(0x3A3F4A)),
                line(rgb(0x9AA3B5), 0.6),
            ),
            shape(
                path::rounded_rect(Rect::new(5.2, 19.1, 9.3, 5.8), 1.7, 1.5).unwrap(),
                solid(rgb(0xD8DCE3)),
                line(rgb(0x6B7280), 0.35),
            ),
        ],
    );
}

#[test]
fn ellipse_rounded_rect_rect_and_arc_wind_alike() {
    assert_matches(
        "direction_mix",
        1.2,
        vec![shape(
            direction_mix().path().unwrap(),
            solid(rgb(0x3A6EA5)),
            None,
        )],
    );
}

#[test]
fn non_zero_union_of_two_ellipses() {
    let mut p = MutablePath::new();
    p.add_ellipse(Rect::new(3.2, 4.1, 13.6, 11.8));
    p.add_ellipse(Rect::new(9.7, 8.3, 14.1, 15.2));
    assert_matches(
        "union_ellipses",
        1.2,
        vec![shape(p.path().unwrap(), solid(rgba(0x5A8F3C, 0.7)), None)],
    );
}

#[test]
fn arct_mouth() {
    assert_matches(
        "arct_mouth",
        1.2,
        vec![
            shape(
                mouth(0.8, 13.1, 2.3).path().unwrap(),
                solid(rgb(0x5B2A2E)),
                None,
            ),
            shape(
                mouth(0.3, 13.4, 18.6).path().unwrap(),
                solid(rgb(0x5B2A2E)),
                line(rgb(INK), 0.5),
            ),
        ],
    );
}

#[test]
fn arc_under_a_non_uniform_scale() {
    assert_matches(
        "arc_scaled",
        1.2,
        vec![
            shape(
                path::ellipse_in(BOWL_RIM).unwrap(),
                solid(rgb(0x7A4E2D)),
                None,
            ),
            shape(
                rim_arc(BOWL_RIM).path().unwrap(),
                None,
                line(rgba(0xFFFFFF, 0.85), 0.55),
            ),
            shape(long_arc().path().unwrap(), None, line(rgb(INK), 0.8)),
        ],
    );
}

#[test]
fn thin_strokes_at_small() {
    let mut quad = MutablePath::new();
    quad.move_to(pt(4.6, 41.2));
    quad.add_quad_curve(pt(40.3, 39.6), pt(22.4, 27.9));
    assert_matches(
        "stroke_thin",
        0.7,
        vec![
            shape(ellipse(12.3, 12.6, 8.1, 7.7), None, line(rgb(INK), 0.3)),
            shape(
                lines(&[pt(3.2, 30.4), pt(40.6, 22.3)], false),
                None,
                line(rgb(INK), 0.25),
            ),
            shape(quad.path().unwrap(), None, line(rgb(INK), 0.3)),
            shape(
                lines(
                    &[
                        pt(25.1, 3.3),
                        pt(29.4, 14.2),
                        pt(33.6, 4.1),
                        pt(38.2, 15.7),
                        pt(42.5, 5.0),
                    ],
                    false,
                ),
                None,
                line(rgb(INK), 0.25),
            ),
        ],
    );
}

#[test]
fn dashes() {
    let mut rocket = MutablePath::new();
    rocket.move_to(pt(3.1, 19.6));
    rocket.add_quad_curve(pt(24.2, 4.3), pt(6.2, 4.1));
    assert_matches(
        "dash",
        1.2,
        vec![
            shape(
                rocket.path().unwrap(),
                None,
                dashed(rgb(0xD98A1F), 0.5, &[0.6, 0.9]),
            ),
            shape(
                lines(&[pt(2.9, 24.3), pt(24.1, 23.6)], false),
                None,
                dashed(rgb(0x8A6D3B), 0.3, &[0.5, 0.7]),
            ),
        ],
    );
}

/// The oracle's `hairlines`: strokes at most 1 device pixel wide, as Core Graphics draws them (1 px
/// wide at their width's share of the color, butt caps, segment by segment so crossings build up),
/// and 2-px streamers along a tight curve.
fn hairlines() -> Vec<Node> {
    let mut out = vec![];
    for (j, w) in [0.2, 0.3, 0.4, 0.5, 0.7, 0.9].into_iter().enumerate() {
        let mut p = MutablePath::new();
        for i in 0..4 {
            let (i, j) = (i as f64, j as f64);
            let (x, y) = (3.0 + i * 6.3 + i * 0.137, 3.0 + j * 4.3 + i * 0.093);
            p.move_to(pt(x - 0.8, y));
            p.add_line(pt(x + 0.8, y));
            let x2 = 30.0 + i * 6.3 + i * 0.137;
            p.move_to(pt(x2, y - 0.8));
            p.add_line(pt(x2, y + 0.8));
        }
        out.push(shape(p.path().unwrap(), None, line(rgb(0xFFE7A0), w)));
    }
    let mut stars = MutablePath::new();
    for i in 0..8 {
        let i = i as f64;
        let (x, y) = (4.0 + i * 6.1 + i * 0.137, 29.0 + i * 0.093);
        stars.move_to(pt(x - 0.8, y));
        stars.add_line(pt(x + 0.8, y));
        stars.move_to(pt(x, y - 0.8));
        stars.add_line(pt(x, y + 0.8));
    }
    out.push(shape(stars.path().unwrap(), None, line(rgb(0xFFE7A0), 0.3)));
    let mut twice = MutablePath::new();
    twice.move_to(pt(2.0, 34.3));
    twice.add_line(pt(20.0, 34.3));
    twice.move_to(pt(2.0, 34.3));
    twice.add_line(pt(20.0, 34.3));
    twice.move_to(pt(2.0, 37.3));
    twice.add_line(pt(20.0, 37.3));
    twice.add_line(pt(2.0, 37.3));
    for k in 0..3 {
        let a = k as f64 * PI / 3.0 + PI / 2.0;
        twice.move_to(pt(30.0 - a.cos() * 3.0, 36.0 - a.sin() * 3.0));
        twice.add_line(pt(30.0 + a.cos() * 3.0, 36.0 + a.sin() * 3.0));
    }
    out.push(shape(twice.path().unwrap(), None, line(rgb(0x1D7A3D), 0.3)));
    let mut streamers = MutablePath::new();
    for i in 0..5 {
        let mut w = MutablePath::new();
        w.move_to(Point::ZERO);
        w.add_curve(pt(0.0, 7.5), pt(2.2, 1.8), pt(-2.2, 5.4));
        let i = i as f64;
        let tr = Affine::translation(5.0 + i * 10.3, 41.1 + i * 0.21).rotated(i * 0.7 - 0.2);
        streamers.add_path(&w, &tr);
    }
    out.push(shape(
        streamers.path().unwrap(),
        None,
        line(rgb(0x2DC2B3), 0.8),
    ));
    out
}

/// Strokes at most a device pixel wide (the sparkler's sparks and stars, snowflakes, knit
/// stitches, keycap edges at Small) at Small and Large.
#[test]
fn hairlines_draw_as_core_graphics_draws_them() {
    for (name, k) in [
        ("stroke_hairline_small", 0.7),
        ("stroke_hairline_large", 1.2),
    ] {
        let image = support::render_sized(k, 64.0, 48.0, hairlines(), &NoText);
        support::assert_parity("primitives", name, &image, &[]);
    }
}

/// The oracle's `thinProps`: thin strokes building up where segments meet (the tea mug's snowflake,
/// T-junctions both ways round, a crossing), curves in two halves overlapping at the split (a tight
/// quarter arc, a long arc, keycap and rounded-rect corners), and lone straight segments along a
/// pixel column or row (true width, square caps).
fn thin_props() -> Vec<Node> {
    let mut out = vec![];
    let mut flake = MutablePath::new();
    let fc = pt(6.3, 6.7);
    for k in 0..6 {
        let a = k as f64 * PI / 3.0 + PI / 2.0;
        flake.move_to(fc);
        flake.add_line(pt(fc.x + a.cos() * 1.8, fc.y + a.sin() * 1.8));
        let mid = pt(fc.x + a.cos() * 1.15, fc.y + a.sin() * 1.15);
        for side in [-1.0, 1.0] {
            let b = a + side * 0.75;
            flake.move_to(mid);
            flake.add_line(pt(mid.x + b.cos() * 0.65, mid.y + b.sin() * 0.65));
        }
    }
    out.push(shape(
        flake.path().unwrap(),
        None,
        line(rgb(0xFFF8EE), 0.55),
    ));
    for (i, vertical_first) in [true, false].into_iter().enumerate() {
        let x = 16.3 + i as f64 * 10.0;
        let mut p = MutablePath::new();
        let v = |p: &mut MutablePath| {
            p.move_to(pt(x, 3.3));
            p.add_line(pt(x, 11.3));
        };
        let h = |p: &mut MutablePath| {
            p.move_to(pt(x, 7.3));
            p.add_line(pt(x + 5.0, 7.3));
        };
        if vertical_first {
            v(&mut p);
            h(&mut p);
        } else {
            h(&mut p);
            v(&mut p);
        }
        out.push(shape(p.path().unwrap(), None, line(rgb(0xFFFFFF), 0.55)));
    }
    let mut cross = MutablePath::new();
    cross.move_to(pt(38.3, 3.3));
    cross.add_line(pt(38.3, 11.3));
    cross.move_to(pt(35.3, 7.3));
    cross.add_line(pt(41.3, 7.3));
    out.push(shape(
        cross.path().unwrap(),
        None,
        line(rgb(0xFFFFFF), 0.55),
    ));
    let mut arc = MutablePath::new();
    arc.add_arc(pt(45.3, 4.3), 1.2, 0.0, PI / 2.0, false);
    out.push(shape(arc.path().unwrap(), None, line(rgb(0xFFFFFF), 0.55)));
    let mut long = MutablePath::new();
    long.add_arc(pt(2.3, 14.3), 14.0, 0.15, 1.35, false);
    out.push(shape(long.path().unwrap(), None, line(rgb(0xFFFFFF), 0.55)));
    let mut key = MutablePath::new();
    key.add_rounded_rect(Rect::new(20.25, 15.15, 9.3, 5.8), 1.7, 1.5);
    out.push(shape(key.path().unwrap(), None, line(rgb(0xD8DCE3), 0.35)));
    let mut rr = MutablePath::new();
    rr.add_rounded_rect(Rect::new(32.3, 14.2, 14.0, 7.0), 3.0, 3.0);
    out.push(shape(rr.path().unwrap(), None, line(rgb(0xFFFFFF), 0.6)));
    out.push(shape(
        lines(&[pt(48.3, 14.3), pt(48.3, 22.3)], false),
        None,
        line(rgb(0xFFFFFF), 0.55),
    ));
    out.push(shape(
        lines(&[pt(20.3, 25.3), pt(30.3, 25.3)], false),
        None,
        line(rgba(0xFFFFFF, 0.95), 0.25),
    ));
    out
}

/// Thin strokes building up as Core Graphics' do, at Small and Large.
#[test]
fn thin_strokes_build_up_as_core_graphics_does() {
    for (name, k) in [
        ("stroke_thin_props_small", 0.7),
        ("stroke_thin_props_large", 1.2),
    ] {
        let image = support::render_sized(k, 64.0, 48.0, thin_props(), &NoText);
        support::assert_parity("primitives", name, &image, &[]);
    }
}

/// The oracle's `longPolylines`: one open run of 300 straight segments (darker where its runs of
/// 127 meet, at points 127 and 254), the same dashed and thin (each run's dash starts afresh), a
/// closed run (whose closing line is its last run's), two paths stroked whole (two subpaths, a run
/// ending in a curve), and runs of 255 segments (whole) and 256 (in runs).
fn long_polylines() -> Vec<Node> {
    let wave = |n: usize, y: f64, x0: f64, x1: f64| -> Vec<Point> {
        (0..n)
            .map(|i| {
                let i = i as f64;
                pt(
                    x0 + i * (x1 - x0) / (n - 1) as f64,
                    y + 1.6 * (i * 0.05).sin(),
                )
            })
            .collect()
    };
    let gray = || line(rgba(0x000000, 0.4), 1.6);
    let mut two = MutablePath::new();
    two.add_lines(&wave(151, 19.3, 2.2, 25.8));
    two.add_lines(&wave(151, 19.3, 27.4, 51.2));
    let mut curved = MutablePath::new();
    curved.add_lines(&wave(280, 33.3, 2.2, 51.2));
    curved.add_quad_curve(pt(52.6, 33.6), pt(52.2, 34.4));
    vec![
        shape(lines(&wave(300, 5.3, 2.2, 51.2), false), None, gray()),
        shape(
            lines(&wave(260, 12.4, 2.2, 51.2), false),
            None,
            dashed(rgba(0x1D7A3D, 0.7), 0.3, &[0.9, 0.6]),
        ),
        shape(two.path().unwrap(), None, gray()),
        shape(lines(&wave(300, 26.3, 2.2, 51.2), true), None, gray()),
        shape(curved.path().unwrap(), None, gray()),
        // 255 segments are stroked whole, 256 in runs.
        shape(lines(&wave(256, 40.3, 2.2, 51.2), false), None, gray()),
        shape(lines(&wave(257, 47.3, 2.2, 51.2), false), None, gray()),
    ]
}

/// A path that is one run of 256 or more straight segments is stroked 127 segments at a time,
/// each run composited on its own (the garland's wire and its shadow).
#[test]
fn long_polylines_are_stroked_in_runs() {
    let image = support::render_sized(1.2, 64.0, 64.0, long_polylines(), &NoText);
    support::assert_parity("primitives", "stroke_long_polylines", &image, &[]);
}

/// The oracle's `thinNonUniform`: the holiday scarf's flakes, knit, a dashed line and an arc, thin,
/// under the scarf's non-uniform scale (drawn as true outlines), and its tail flakes scaled alike
/// (thin lines).
fn thin_non_uniform() -> Vec<Node> {
    let flake = |p: Point, r: f64| {
        let mut f = MutablePath::new();
        for k in 0..3 {
            let a = k as f64 * PI / 3.0 + PI / 2.0;
            f.move_to(pt(p.x - a.cos() * r, p.y - a.sin() * r));
            f.add_line(pt(p.x + a.cos() * r, p.y + a.sin() * r));
        }
        f.path().unwrap()
    };
    let (green, cream) = (rgb(0x1D7A3D), rgba(0xFFF4E0, 0.95));
    let mut out = vec![];
    for i in 0..5 {
        let i = i as f64;
        let x = 4.3 + i * 6.9 + i * 0.137;
        for (j, (sx, sy, r, color)) in [
            (1.0089, 1.0163, 1.05, green),
            (1.0126, 1.0126, 1.05, green),
            (1.0089, 1.0163, 0.8, cream),
        ]
        .into_iter()
        .enumerate()
        {
            let p = pt(x, 3.6 + j as f64 * 4.4 + i * 0.093);
            out.push(shape(flake(p, r), None, line(color, 0.28)).with_transform(scale(sx, sy, p)));
        }
    }
    let about = pt(20.0, 20.0);
    let mut knit = MutablePath::new();
    let mut t = 2.3;
    while t < 30.0 {
        knit.move_to(pt(t - 0.55, 16.6));
        knit.add_line(pt(t, 17.45));
        knit.add_line(pt(t + 0.55, 16.6));
        t += 1.43;
    }
    out.push(
        shape(knit.path().unwrap(), None, line(rgba(0x8E1F2B, 0.55), 0.35))
            .with_transform(scale(1.0089, 1.0163, about)),
    );
    out.push(
        shape(
            lines(&[pt(2.4, 20.3), pt(30.1, 21.6)], false),
            None,
            dashed(rgb(0x3F6B4A), 0.3, &[0.5, 0.7]),
        )
        .with_transform(scale(1.0089, 1.0163, about)),
    );
    let mut arc = MutablePath::new();
    arc.add_arc(pt(15.3, 28.4), 5.5, 0.2, 2.9, false);
    out.push(
        shape(arc.path().unwrap(), None, line(rgb(0xFFFFFF), 0.4))
            .with_transform(scale(1.0089, 1.0163, about)),
    );
    out
}

/// A thin stroke is drawn as Core Graphics' thin lines only under a transform that scales x and
/// y alike; under any other, as its true outline.
#[test]
fn thin_strokes_under_a_non_uniform_scale_are_outlines() {
    assert_matches("stroke_thin_nonuniform", 0.9, thin_non_uniform());
}

/// The oracle's `wideEdges`: the headphones' band at the reference raster's sub-pixel spot at 180
/// pt and the confetti's streamers at 320 pt, wide strokes whose edges run nearly along the pixel
/// grid.
fn wide_edges() -> Vec<Node> {
    let mut band = MutablePath::new();
    band.move_to(pt(68.5, 54.0));
    band.add_curve(pt(131.5, 54.0), pt(66.0, 22.0), pt(134.0, 22.0));
    let band = band.copy_using(&Affine::translation(-60.0, -20.0 - 1.0 / 3.0));
    let mut streamers = MutablePath::new();
    for i in 0..4 {
        let mut w = MutablePath::new();
        w.move_to(Point::ZERO);
        w.add_curve(pt(0.0, 7.5), pt(2.2, 1.8), pt(-2.2, 5.4));
        let i = i as f64;
        let tr = Affine::translation(12.0 + i * 6.0, 20.6 + i * 0.21).rotated(i * 0.7 - 0.2);
        streamers.add_path(&w, &tr);
    }
    vec![
        shape(band.path().unwrap(), None, line(rgb(0xE9D85A), 5.0)),
        shape(band.path().unwrap(), None, line(rgb(0x2C2C2E), 3.6)),
        shape(streamers.path().unwrap(), None, line(rgb(0xFFFFFF), 0.8))
            .with_transform(make_scale(16.0 / 9.0, 16.0 / 9.0)),
    ]
}

/// A wide stroke's edge lands where Core Graphics' exact coverage puts it, not on tiny-skia's
/// quarter-pixel grid. Filled by tiny-skia this case comes to 30.25 levels at its worst block,
/// just inside the metric, while the scene at 180 pt went past it; measured along the rows, to
/// 12.75. The bound below (stricter than the metric, which it doesn't replace) holds the fix.
#[test]
fn wide_strokes_have_exact_edges() {
    let image = support::render_sized(0.9, 80.0, 48.0, wide_edges(), &NoText);
    let result = support::assert_parity("primitives", "stroke_wide_edges", &image, &[]);
    assert!(result.worst_block <= 16.0, "{result:?}");
}

#[test]
fn diagonal_gradient_in_unit_space() {
    assert_matches(
        "gradient_diagonal",
        0.16,
        vec![gradient(
            CANVAS,
            pt(0.15, 0.0),
            pt(0.85, 1.0),
            &[rgb(0xF2C14E), rgb(0x3A6EA5), rgb(0xE0607E)],
            None,
        )],
    );
}

#[test]
fn four_stop_alpha_gradient() {
    assert_matches(
        "gradient_alpha4",
        1.2,
        vec![
            shape(rect(2.0, 2.0, 11.0, 22.0), solid(rgb(0xC98A4B)), None),
            gradient(
                Rect::new(3.5, 2.5, 19.0, 21.0),
                pt(0.5, 0.0),
                pt(0.5, 1.0),
                &[
                    rgba(0xFFFFFF, 0.22),
                    rgba(0xFFFFFF, 0.0),
                    rgba(0x000000, 0.0),
                    rgba(0x2A1A10, 0.42),
                ],
                Some(&[0.0, 0.4, 0.6, 1.0]),
            ),
        ],
    );
}

#[test]
fn stroked_path_mask() {
    let black = rgb(0x000000);
    let turned = Node::group(
        ID,
        vec![shape(
            lines(
                &[
                    pt(4.0, 22.0),
                    pt(10.0, 25.0),
                    pt(18.0, 23.0),
                    pt(23.0, 18.0),
                ],
                false,
            ),
            None,
            line(black, 2.6),
        )],
    )
    .with_transform(rotation(0.3, pt(13.0, 12.0)));
    let mask = Mask::Shapes(
        vec![
            shape(ellipse(13.0, 12.0, 9.0, 7.0), None, line(black, 2.6)),
            turned,
        ]
        .into(),
    );
    assert_matches(
        "mask_stroked",
        1.2,
        vec![
            group(vec![gradient(
                CANVAS,
                pt(0.15, 0.0),
                pt(0.85, 1.0),
                &[rgb(0xF2C14E), rgb(0x3A6EA5)],
                None,
            )])
            .with_mask(mask),
        ],
    );
}

#[test]
fn nested_masks() {
    let black = solid(rgb(0x000000));
    let content = group(vec![
        shape(ellipse(13.0, 12.0, 6.2, 6.4), solid(rgb(0xF2C14E)), None),
        shape(ellipse(13.5, 12.4, 2.2, 4.6), solid(rgb(0x1A1A1A)), None),
        shape(rect(5.0, 3.0, 16.0, 6.5), solid(rgb(FUR)), None),
        shape(
            lines(&[pt(6.0, 9.5), pt(20.0, 9.5)], false),
            None,
            line(rgb(0x3B2A1E), 0.9),
        ),
    ])
    .with_mask(Mask::Shapes(
        vec![shape(ellipse(13.0, 12.0, 6.2, 6.4), black.clone(), None)].into(),
    ));
    let upper = group(vec![
        shape(ellipse(13.0, 13.0, 12.0, 11.0), solid(rgb(FUR)), None),
        content,
    ])
    .with_mask(Mask::Shapes(
        vec![shape(rect(-10.0, -200.0, 220.0, 216.5), black, None)].into(),
    ));
    assert_matches("mask_nested", 1.2, vec![upper]);
}

fn group_opacity_nodes() -> Vec<Node> {
    vec![
        group(vec![
            shape(ellipse(8.5, 8.7, 6.0, 6.0), solid(rgb(0xD9473B)), None),
            shape(ellipse(14.6, 9.1, 6.0, 6.0), solid(rgb(0x3A6EA5)), None),
        ])
        .with_opacity(0.5),
        shape(
            ellipse(13.2, 19.8, 9.0, 4.2),
            solid(rgb(0xF2C14E)),
            line(rgb(0x1A1A1A), 1.6),
        )
        .with_opacity(0.5),
    ]
}

#[test]
fn group_opacity_over_overlapping_shapes() {
    assert_matches("group_opacity", 1.2, group_opacity_nodes());
}

/// `render(in:)` composites a layer's subtree (and a shape's fill + stroke) before applying its
/// opacity, so overlaps never show through.
#[test]
fn render_in_honours_group_opacity() {
    let cg = reference("group_opacity");
    // Inside both circles: only the upper (blue) one at half alpha; per-layer opacity would give
    // α 191 with red mixed in.
    let p = cg.pixel(27, 21).unwrap();
    let blue = [0x3A, 0x6E, 0xA5].map(|c: u8| (c as f64 * 0.5).round() as i32);
    let got = [p.red(), p.green(), p.blue()].map(|c| c as i32);
    assert!((p.alpha() as i32 - 128).abs() <= 1, "alpha {}", p.alpha());
    for (g, b) in got.iter().zip(blue) {
        assert!((g - b).abs() <= 2, "overlap {got:?}, expected {blue:?}");
    }
    // Inside the stroke's inner half, over the fill: the stroke alone at half alpha.
    let s = cg.pixel(52, 47).unwrap();
    assert!((s.alpha() as i32 - 128).abs() <= 1, "alpha {}", s.alpha());
    assert!((s.red() as i32 - 13).abs() <= 2, "stroke red {}", s.red());
    // And our rasterizer agrees, pixel for pixel at those spots.
    let rust = render(1.2, group_opacity_nodes());
    for (x, y) in [(27, 21), (52, 47)] {
        let (a, b) = (cg.pixel(x, y).unwrap(), rust.pixel(x, y).unwrap());
        assert!(
            (a.alpha() as i32 - b.alpha() as i32).abs() <= 1,
            "({x}, {y}): cg {a:?}, rust {b:?}"
        );
    }
}

/// `render(in:)` draws siblings in sublayer order whatever their `zPosition`, so the renderers emit
/// children in sublayer order and never sort by z.
#[test]
fn render_in_ignores_zposition() {
    let cg = reference("zposition");
    // The first sibling (red, zPosition 120) is under the second (blue, zPosition 100).
    let p = cg.pixel(32, 32).unwrap();
    assert_eq!(
        (p.red(), p.green(), p.blue(), p.alpha()),
        (0x3A, 0x6E, 0xA5, 255)
    );
    assert_matches(
        "zposition",
        1.2,
        vec![
            group(vec![shape(
                rect(3.0, 3.0, 14.0, 14.0),
                solid(rgb(0xD9473B)),
                None,
            )]),
            group(vec![shape(
                rect(10.0, 10.0, 14.0, 14.0),
                solid(rgb(0x3A6EA5)),
                None,
            )]),
        ],
    );
}

#[test]
fn transform_concat_chain() {
    let arrow = lines(
        &[
            pt(6.0, 8.0),
            pt(18.0, 8.0),
            pt(18.0, 5.0),
            pt(23.0, 11.0),
            pt(18.0, 17.0),
            pt(18.0, 14.0),
            pt(6.0, 14.0),
        ],
        true,
    );
    let g2 = group(vec![shape(
        arrow,
        solid(rgb(0x5A8F3C)),
        line(rgb(0x1A1A1A), 0.6),
    )])
    .with_transform(concat(
        scale(1.3, 0.7, pt(12.0, 12.0)),
        make_translation(2.0, -1.5),
    ));
    let g1 = group(vec![
        g2,
        shape(ellipse(7.0, 20.0, 3.0, 2.0), solid(rgb(0xD9473B)), None),
    ])
    .with_transform(rotation(0.5, pt(13.0, 13.0)));
    assert_matches("transform_concat", 1.2, vec![g1]);
}

#[test]
fn head_union_stroked() {
    let (head, tufts) = head_parts();
    let node = || {
        union_outline(&head, &tufts)
            .unwrap()
            .node(ID, solid(rgb(FUR)), line(rgb(INK), 0.9))
    };
    assert_matches(
        "union_head",
        1.2,
        vec![group(vec![node()]).with_transform(make_translation(-112.0, -55.0))],
    );
    assert_matches(
        "union_head_left",
        0.7,
        vec![group(vec![node()]).with_transform(make_translation(-60.0, -50.0))],
    );
}

#[test]
fn mitten_union_stroked() {
    assert_matches(
        "union_mitten",
        1.2,
        vec![mitten_edge().node(ID, solid(rgb(FUR)), line(rgb(INK), 1.0))],
    );
}

/// `RGBA::gradient_mix` (CA's blend through Generic RGB, gamut clip included) against what a
/// two-color `CAGradientLayer` stores, pixel centers at t = (x + 0.5) / 64. Within 2 levels:
/// CG's own conversion rounds 2 off on a few saturated samples (pure red → green, white → ink);
/// 170 of the 176 are within 1.
#[test]
fn gradient_blend_matches_core_animation() {
    let table = std::fs::read_to_string(data("gradient.txt")).unwrap();
    let mut rows = 0;
    for l in table.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = l.split(' ').collect();
        let hex = |s: &str| u32::from_str_radix(s, 16).unwrap();
        let num = |s: &str| s.parse::<f64>().unwrap();
        let (a, b) = (rgba(hex(f[0]), num(f[2])), rgba(hex(f[1]), num(f[3])));
        let x = num(f[4]);
        let c = RGBA::gradient_mix(a, b, (x + 0.5) / 64.0);
        let ours = [c.r * c.a, c.g * c.a, c.b * c.a, c.a].map(|v| (v * 255.0).round() as i32);
        let cg: Vec<i32> = f[5..9].iter().map(|s| s.parse().unwrap()).collect();
        for (o, g) in ours.iter().zip(&cg) {
            assert!((o - g).abs() <= 2, "{l}: ours {ours:?}");
        }
        rows += 1;
    }
    assert_eq!(rows, 4 * 2 * 22);
}

/// `RGBA::gray` against what CG stores for `CGColor(gray:alpha:)` in sRGB: the two rendered
/// swatches (0.5 and 0.95), and the whole curve from `gray.txt`.
#[test]
fn gray_matches_core_graphics() {
    let level = |white: f64| (RGBA::gray(white, 1.0).r * 255.0).round() as i32;
    let cg = reference("gray_swatch");
    for (x, white) in [(8, 0.5), (40, 0.95)] {
        let p = cg.pixel(x, 32).unwrap();
        for c in [p.red(), p.green(), p.blue()] {
            assert!(
                (c as i32 - level(white)).abs() <= 1,
                "gray {white}: CG stores {c}, RGBA::gray gives {}",
                level(white)
            );
        }
        assert_eq!(p.alpha(), 255);
    }
    let table = std::fs::read_to_string(data("gray.txt")).unwrap();
    let mut rows = 0;
    for l in table.lines().filter(|l| !l.starts_with('#')) {
        let (v, stored) = l.split_once(' ').unwrap();
        let (v, stored): (f64, i32) = (v.parse().unwrap(), stored.parse().unwrap());
        assert!(
            (level(v) - stored).abs() <= 1,
            "gray {v}: CG stores {stored}, RGBA::gray gives {}",
            level(v)
        );
        assert_eq!(RGBA::gray(v, 0.3).a, 0.3);
        rows += 1;
    }
    assert_eq!(rows, 25);
    assert_matches(
        "gray_swatch",
        1.0,
        vec![
            shape(
                rect(0.0, 0.0, 16.0, 32.0),
                solid(RGBA::gray(0.5, 1.0)),
                None,
            ),
            shape(
                rect(16.0, 0.0, 16.0, 32.0),
                solid(RGBA::gray(0.95, 1.0)),
                None,
            ),
        ],
    );
}
