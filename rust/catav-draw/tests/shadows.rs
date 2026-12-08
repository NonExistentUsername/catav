//! Shadows checked against Core Animation's `render(in:)`.
//!
//! The oracle script `tests/data/cg_refs.swift` (port-words: ok, a live script) renders every case
//! into `tests/data/cg/shadow/<case>.png` (scale 2, sRGB, premultiplied, as the reference raster
//! does). Each test builds the same layers as display-list nodes, renders them at the same
//! transform and holds them to the parity metric. Renders and sheets go to `target/tmp/shadows/`.
//!
//! What `render(in:)` does with a shadow, pinned here (and fitted in `raster::blur`):
//! - the shadow comes from the layer's drawn content (fill and stroke), never from `shadowPath`,
//!   so a layer that draws nothing (the ground shadows) casts none; the parity renderers emit
//!   such shadows with `path: None`;
//! - the blur is a sampled Gaussian, σ = ⌈2·radius·k⌉ / 2 px, cut at ±2σ, and the offset is
//!   rounded to whole pixels; both in the context's base space, so the context's ×2 never reaches
//!   them;
//! - a layer's own opacity applies to its shadow and its content one after the other (the shadow
//!   shows through half-transparent content); an ancestor's opacity composites both first.

#![cfg_attr(
    not(target_os = "macos"),
    allow(dead_code, unused_imports) // the SF-metric tests are macOS-only
)]

mod support;

use catav_core::geom::{Point, Rect, Vector};
use catav_draw::color::RGBA;
use catav_draw::display_list::{Align, FontKind, make_translation};
use catav_draw::display_list::{Node, NodeId, Paint, Shadow, Stroke, TextRun};
#[cfg(target_os = "macos")]
use catav_draw::fonts::MacFonts;
use catav_draw::fonts::NoText;
use catav_draw::parity::ParityResult;
use catav_draw::path::{self, MutablePath};
use catav_draw::raster::{self, Cache, blur};
use support::{assert_parity, base, canvas, data, references_in, render_sized};
use tiny_skia::{Path, Pixmap};

const ID: NodeId = NodeId::new("case");

const RADII: [f64; 7] = [1.4, 1.5, 2.0, 2.2, 2.4, 3.2, 6.0];
const SCALES: [f64; 2] = [0.7, 1.2];
/// The shadow cases' side, in points.
const SIDE: f64 = 40.0;

const LIT_KEY: u32 = 0x5A8FD8;
const IRIS: u32 = 0xF2C14E;
const BOLT_FILL: u32 = 0xFFD23F;
const BOLT_EDGE: u32 = 0xB8860B;
const GLOW: u32 = 0xF3F7FF;
const INK: u32 = 0x2B2118;

fn rgb(hex: u32) -> RGBA {
    RGBA::hex(hex, 1.0)
}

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

fn shape(p: Path, fill: Option<Paint>, stroke: Option<Stroke>) -> Node {
    Node::shape(ID, p, fill, stroke)
}

fn shadow(color: RGBA, opacity: f32, radius: f64, offset: Vector, path: Option<Path>) -> Shadow {
    Shadow {
        color,
        opacity,
        radius: radius as f32,
        offset,
        path: path.map(Into::into),
    }
}

fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> Path {
    path::ellipse_in(Rect::new(cx - rx, cy - ry, 2.0 * rx, 2.0 * ry)).unwrap()
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Path {
    path::rect(Rect::new(x, y, w, h)).unwrap()
}

fn pt(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

/// `ChargingBolt`'s outline, with its top at `o`.
fn bolt(o: Point) -> Path {
    let mut p = MutablePath::new();
    p.move_to(pt(o.x + 1.6, o.y));
    p.add_line(pt(o.x - 1.8, o.y + 4.6));
    p.add_line(pt(o.x + 0.3, o.y + 4.6));
    p.add_line(pt(o.x - 1.0, o.y + 8.0));
    p.add_line(pt(o.x + 2.6, o.y + 3.2));
    p.add_line(pt(o.x + 0.5, o.y + 3.2));
    p.close_subpath();
    p.path().unwrap()
}

fn case(kind: &str, r: f64, k: f64) -> String {
    format!("shadow/{kind}_r{r:.1}_k{k:.1}")
}

fn check(name: &str, k: f64, width: f64, height: f64, nodes: Vec<Node>) -> ParityResult {
    let rust = render_sized(k, width, height, nodes, &NoText);
    assert_parity("shadows", name, &rust, &[])
}

// MARK: - Every reference has a test

#[test]
fn every_reference_has_a_case() {
    let mut cases: Vec<String> = Vec::new();
    for r in RADII {
        for k in SCALES {
            for kind in ["path", "alpha", "edge"] {
                cases.push(case(kind, r, k).trim_start_matches("shadow/").to_string());
            }
        }
    }
    for k in SCALES {
        cases.push(format!("popup_k{k:.1}"));
        cases.push(format!("underglow_k{k:.1}"));
    }
    cases.push("ground_k0.7".into());
    cases.push("opacity_k1.2".into());
    cases.sort();
    assert_eq!(references_in("shadow"), cases);
}

// MARK: - The blur

/// The fit data: `edge_r<radius>_k<k>` casts a red shadow 24 pt left of a tall blue strip, so
/// every row shows the shadow's rising edge whole (red channel), centered between pixels 63 and
/// 64. Each profile is fitted with a Gaussian sampled at whole pixels and cut at ±2σ, σ in half
/// pixels from 0.5 to 10: the best σ is `sigma_for(radius, 2k)`, and with it every pixel of the
/// profile is within a level of Core Graphics.
#[test]
fn sigma_for_is_fitted_on_the_edge_profiles() {
    let mut report = String::new();
    for r in RADII {
        for k in SCALES {
            let name = case("edge", r, k);
            let cg = support::reference(&name);
            let row = cg.height() / 2;
            // The shadow, up to where the strip starts (88 px).
            let profile: Vec<f32> = (0..88)
                .map(|x| cg.pixel(x, row).unwrap().red() as f32)
                .collect();
            let model = |sigma: f32| -> Vec<f32> {
                let kernel = blur::kernel(sigma);
                let reach = (kernel.len() / 2) as i32;
                (0..88)
                    .map(|x: i32| {
                        // The mask is 1 from pixel 64 on; the blur sums the taps landing there.
                        let covered: f32 = (-reach..=reach)
                            .filter(|i| x + i >= 64)
                            .map(|i| kernel[(i + reach) as usize])
                            .sum();
                        covered * 255.0
                    })
                    .collect()
            };
            let error = |m: &[f32]| -> (f32, f32) {
                let sq: f32 = m.iter().zip(&profile).map(|(a, b)| (a - b) * (a - b)).sum();
                let worst = m
                    .iter()
                    .zip(&profile)
                    .map(|(a, b)| (a - b).abs() as f64)
                    .fold(0.0, catav_core::math::max) as f32;
                ((sq / m.len() as f32).sqrt(), worst)
            };
            let (best, (rms, _)) = (1..=20)
                .map(|h| h as f32 / 2.0)
                .map(|sigma| (sigma, error(&model(sigma))))
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
                .unwrap();
            let sigma = blur::sigma_for(r as f32, (2.0 * k) as f32);
            let (_, worst) = error(&model(sigma));
            report += &format!(
                "radius {r} k {k}: best σ {best} px (rms {rms:.2}), sigma_for {sigma}, worst {worst:.2}\n"
            );
            assert_eq!(best, sigma, "{name}\n{report}");
            assert!(worst <= 1.0, "{name}: worst {worst}\n{report}");
        }
    }
    println!("{report}");
}

/// The edge probes themselves, drawn and held to the metric.
#[test]
fn edge_profiles() {
    for r in RADII {
        for k in SCALES {
            // The strip's left edge at 44 pt, the shadow 24 pt further left.
            let strip = shape(
                rect(44.0 / k, -10.0, 40.0 / k, 200.0),
                solid(rgb(0x0000FF)),
                None,
            )
            .with_shadow(shadow(
                rgb(0xFF0000),
                1.0,
                r,
                Vector::new(-24.0 / k, 0.0),
                None,
            ));
            check(&case("edge", r, k), k, 64.0, 8.0, vec![strip]);
        }
    }
}

// MARK: - The cases

/// A lit keycap, `shadowPath` = its path: `render(in:)` casts the shadow from the fill and the
/// edge, so the parity renderer emits it without the path.
fn keycap(r: f64, k: f64, with_path: bool) -> Vec<Node> {
    let m = SIDE / 2.0 / k;
    let cap = path::rounded_rect(Rect::new(m - 5.5, m - 3.5, 11.0, 7.0), 1.7, 1.5).unwrap();
    let lit = rgb(LIT_KEY);
    let s = shadow(lit, 0.8, r, Vector::ZERO, with_path.then(|| cap.clone()));
    vec![shape(cap, solid(lit), line(lit, 0.35)).with_shadow(s)]
}

#[test]
fn keycap_shadows_at_every_radius_and_scale() {
    for r in RADII {
        for k in SCALES {
            check(&case("path", r, k), k, SIDE, SIDE, keycap(r, k, false));
        }
    }
}

/// With its path, the shadow misses the edge's outer half (0.175 units): still within the
/// metric, but the parity renderer leaves the path out.
#[test]
fn keycap_shadows_from_the_path_stay_close() {
    for r in RADII {
        for k in SCALES {
            check(&case("path", r, k), k, SIDE, SIDE, keycap(r, k, true));
        }
    }
}

/// The night eye glow (a 0.35-alpha fill) and the charging bolt (fill + edge), shadowed from
/// their content.
fn glow_and_bolt(r: f64, k: f64) -> Vec<Node> {
    let m = SIDE / 2.0 / k;
    let glow = shape(
        ellipse(m - 4.0, m, 6.8, 7.0),
        solid(RGBA::hex(IRIS, 0.35)),
        None,
    )
    .with_shadow(shadow(rgb(IRIS), 0.95, r, Vector::ZERO, None));
    let b = shape(
        bolt(pt(m + 7.0, m - 4.0)),
        solid(rgb(BOLT_FILL)),
        line(rgb(BOLT_EDGE), 0.35),
    )
    .with_shadow(shadow(rgb(BOLT_FILL), 0.8, r, Vector::ZERO, None));
    vec![glow, b]
}

#[test]
fn content_alpha_shadows_at_every_radius_and_scale() {
    for r in RADII {
        for k in SCALES {
            check(&case("alpha", r, k), k, SIDE, SIDE, glow_and_bolt(r, k));
        }
    }
}

/// `popup <k> <font size> <text width>` from `text_metrics.txt`.
fn popup_metrics(k: f64) -> (f64, f64) {
    let text = std::fs::read_to_string(data("text_metrics.txt")).unwrap();
    for l in text.lines() {
        let v: Vec<&str> = l.split(' ').collect();
        if v[0] == "popup" && v[1].parse::<f64>().unwrap() == k {
            return (v[2].parse().unwrap(), v[3].parse().unwrap());
        }
    }
    panic!("no popup line for k {k}");
}

/// `CatRenderer.pop`'s bubble, opaque, with its label "W": shadow α 0.3, r 2, offset (0, 1).
fn popup(k: f64, with_path: bool) -> Vec<Node> {
    let (font_size, text_width) = popup_metrics(k);
    let m = SIDE / 2.0 / k;
    let h = font_size * 1.45;
    let w = catav_core::math::max(h, text_width + 10.0);
    let tail = 2.4;
    let mut p = MutablePath::new();
    p.add_rounded_rect(Rect::new(0.0, 0.0, w, h), h / 2.0, h / 2.0);
    p.move_to(pt(w / 2.0 - 2.6, h - 0.5));
    p.add_line(pt(w / 2.0, h + tail));
    p.add_line(pt(w / 2.0 + 2.6, h - 0.5));
    p.close_subpath();
    let path = p.path().unwrap();
    let label = TextRun {
        id: NodeId::new("popupLabel"),
        text: "W".into(),
        font: FontKind::Rounded,
        size: font_size as f32,
        weight: 0.4,
        color: rgb(INK),
        frame: Rect::new(0.0, (h - font_size * 1.22) / 2.0 + 0.2, w, font_size * 1.25),
        align: Align::Center,
        upright: true,
    };
    // Anchor (0.5, 1) at (m, m + (h + tail) / 2): the bubble's bounds start half its width to
    // the left and its full height up.
    let s = shadow(
        RGBA::gray(0.0, 1.0),
        0.3,
        2.0,
        Vector::new(0.0, 1.0),
        with_path.then(|| path.clone()),
    );
    vec![
        Node::group(
            NodeId::new("pop"),
            vec![shape(path, solid(rgb(IRIS)), None), Node::Text(label)],
        )
        .with_transform(make_translation(m - w / 2.0, m - (h + tail) / 2.0))
        .with_shadow(s),
    ]
}

#[cfg(target_os = "macos")]
fn check_popup(k: f64, with_path: bool) {
    if !support::recorded_fonts_present("popup shadow") {
        return;
    }
    let fonts = MacFonts::load().expect("SF fonts");
    let nodes = popup(k, with_path);
    let rects = canvas(nodes.clone()).text_rects(base(k));
    assert_eq!(rects.len(), 1);
    let rust = render_sized(k, SIDE, SIDE, nodes, &fonts);
    assert_parity("shadows", &format!("shadow/popup_k{k:.1}"), &rust, &rects);
}

/// The pop-up's offset is (0, 1) canvas units: k px in base space, rounded to 1 px at both
/// sizes, downward.
#[test]
#[cfg(target_os = "macos")]
fn popup_shadow_with_its_offset() {
    for k in SCALES {
        check_popup(k, false);
    }
}

/// A fill-only layer's `shadowPath` is its own outline: drawing the shadow from the path gives
/// the same picture as from the content.
#[test]
#[cfg(target_os = "macos")]
fn popup_shadow_from_its_path_is_the_same() {
    for k in SCALES {
        check_popup(k, true);
    }
}

/// The key pitch of the ANSI keyboard on the canvas.
fn pitch() -> (f64, f64) {
    let w = 156.0 / 14.5;
    (w, w * 0.62)
}

/// 16 × 4 keys from (2, 2): the inset keycap rects.
fn key_rects() -> Vec<Rect> {
    let (pw, ph) = pitch();
    let mut out = Vec::new();
    for row in 0..4 {
        for col in 0..16 {
            out.push(
                Rect::new(2.0 + col as f64 * pw, 2.0 + row as f64 * ph, pw, ph)
                    .inset_by(0.55, 0.45),
            );
        }
    }
    out
}

/// The backlight's underglow: 64 overlapping rounded rects in one path, shadowed as one shape
/// (overlaps don't add up), at layer opacity 0.3, between the body and the keycaps.
#[test]
fn underglow_of_overlapping_rects() {
    let (pw, ph) = pitch();
    for k in SCALES {
        let mut glow = MutablePath::new();
        for r in key_rects() {
            glow.add_rounded_rect(r.inset_by(-0.7, -0.7), 1.2, 1.2);
        }
        let mut nodes = vec![shape(
            rect(0.0, 0.0, 200.0, 172.0),
            solid(rgb(0x2A2D34)),
            None,
        )];
        nodes.push(
            shape(glow.path().unwrap(), solid(rgb(GLOW)), None)
                .with_shadow(shadow(rgb(GLOW), 0.9, 1.4, Vector::ZERO, None))
                .with_opacity(0.3),
        );
        for r in key_rects() {
            nodes.push(shape(
                path::rounded_rect(r, 1.7, 1.5).unwrap(),
                solid(rgb(0x3A3F4A)),
                line(rgb(0x4A5060), 0.35),
            ));
        }
        let width = ((16.0 * pw + 4.0) * k).ceil();
        let height = ((4.0 * ph + 4.0) * k).ceil();
        check(
            &format!("shadow/underglow_k{k:.1}"),
            k,
            width,
            height,
            nodes,
        );
    }
}

/// The ground shadows are shadow-only layers (no fill, a `shadowPath`): `render(in:)` draws
/// nothing for them, so neither does the parity renderer.
#[test]
fn shadow_only_layers_cast_nothing_under_render_in() {
    let k = 0.7;
    let body = Rect::new(6.0, 10.0, 45.0, 28.0);
    let cg = support::reference("shadow/ground_k0.7");
    // Nothing but the body: every pixel off it is clear.
    let s = (2.0 * k) as f32;
    for y in 0..cg.height() {
        for x in 0..cg.width() {
            let (cx, cy) = ((x as f32 + 0.5) / s, (y as f32 + 0.5) / s);
            let off = (cx as f64) < body.min_x() - 0.5
                || (cx as f64) > body.max_x() + 0.5
                || (cy as f64) < body.min_y() - 0.5
                || (cy as f64) > body.max_y() + 0.5;
            if off {
                assert_eq!(cg.pixel(x, y).unwrap().alpha(), 0, "({x}, {y})");
            }
        }
    }
    let ground = |with_path: bool| {
        let shadows = [
            (
                Rect::new(
                    body.min_x() - 2.0,
                    body.max_y() - 6.0,
                    body.width() + 4.0,
                    14.0,
                ),
                7.0,
                0.18,
                6.0,
            ),
            (
                Rect::new(
                    body.min_x() + 3.0,
                    body.max_y() + 0.5,
                    body.width() - 6.0,
                    3.0,
                ),
                1.5,
                0.35,
                1.5,
            ),
        ];
        let layers = shadows
            .iter()
            .map(|&(r, corner, opacity, radius)| {
                let p = path::rounded_rect(r, corner, corner).unwrap();
                Node::group(ID, Vec::new()).with_shadow(shadow(
                    RGBA::gray(0.0, 1.0),
                    opacity,
                    radius,
                    Vector::ZERO,
                    with_path.then_some(p),
                ))
            })
            .collect::<Vec<_>>();
        vec![
            Node::group(NodeId::new("shadowGroup"), layers).as_static(),
            shape(
                path::rounded_rect(body, 5.5, 5.0).unwrap(),
                solid(rgb(0x2A2D34)),
                None,
            ),
        ]
    };
    check("shadow/ground_k0.7", k, SIDE, SIDE, ground(false));
    // With their paths the rasterizer does draw them (what on-screen Core Animation shows).
    let drawn = render_sized(k, SIDE, SIDE, ground(true), &NoText);
    let below = drawn
        .pixel((25.0 * s) as u32, ((body.max_y() + 2.0) as f32 * s) as u32)
        .unwrap();
    assert!(below.alpha() > 0, "{below:?}");
}

/// A layer's own opacity applies to its shadow and to its content one after the other, so the
/// shadow shows through the half-transparent content: (a) a fill, (b) a fill + stroke. Under a
/// group's opacity (c), shadow and content are composited first.
#[test]
fn own_opacity_applies_to_shadow_and_content_separately() {
    let (red, blue) = (rgb(0xD9473B), rgb(0x3A6EA5));
    let s = || shadow(red, 1.0, 1.4, Vector::new(1.5, 1.5), None);
    let nodes = vec![
        shape(rect(3.0, 3.0, 10.0, 8.0), solid(blue), None)
            .with_shadow(s())
            .with_opacity(0.5),
        shape(rect(19.0, 3.0, 10.0, 8.0), solid(blue), line(rgb(INK), 1.0))
            .with_shadow(s())
            .with_opacity(0.5),
        Node::group(
            ID,
            vec![shape(rect(11.0, 19.0, 10.0, 8.0), solid(blue), None).with_shadow(s())],
        )
        .with_opacity(0.5),
    ];
    let cg = support::reference("shadow/opacity_k1.2");
    // Inside (a), where the shadow lies under the content: red shows through, α 0.75.
    let p = cg.pixel(26, 20).unwrap();
    assert!((p.alpha() as i32 - 191).abs() <= 2, "(a) {p:?}");
    assert!(p.red() > 40, "(a) {p:?}");
    // Inside (c): the content alone at half alpha.
    let q = cg.pixel(45, 60).unwrap();
    assert!((q.alpha() as i32 - 128).abs() <= 2, "(c) {q:?}");
    check("shadow/opacity_k1.2", 1.2, SIDE, SIDE, nodes);
}

/// A shadow costs what it covers: one keycap's shadow on a Large target (480 × 412 px) draws its
/// content into a layer the size of the keycap's device bounds (plus a pixel of anti-aliasing),
/// never into a target-size one, and still matches the keycap case pixel for pixel.
#[test]
fn a_small_shadow_on_a_large_target_works_on_its_own_bounds() {
    let k = 1.2;
    let nodes = keycap(2.2, k, false);
    let mut cache = Cache::new();
    let mut large = Pixmap::new(480, 412).unwrap();
    raster::render(
        &canvas(nodes.clone()),
        &mut large,
        base(k),
        &NoText,
        &mut cache,
    );
    let sizes = cache.spare_sizes();
    assert!(!sizes.is_empty(), "the content went through the cache");
    // The keycap: 11 × 7 units at 2.4 px per unit, its 0.35 edge, a pixel either side.
    let (w, h) = ((11.35 * 2.4) as u32 + 4, (7.35 * 2.4) as u32 + 4);
    for (lw, lh) in sizes {
        assert!(
            lw <= w && lh <= h,
            "a {lw} × {lh} layer for a {w} × {h} shadow"
        );
    }
    // The same pixels as on the case's own 80 × 80 target.
    let small = render_sized(k, SIDE, SIDE, nodes, &NoText);
    for y in 0..small.height() {
        for x in 0..small.width() {
            assert_eq!(small.pixel(x, y), large.pixel(x, y), "({x}, {y})");
        }
    }
}

/// A mask on the shadowed group itself clips the shadow with the content (no app layer has both,
/// so this isn't checked against Core Animation), on any target size.
#[test]
fn a_mask_on_a_shadowed_group_clips_shadow_and_content() {
    let k = 1.2;
    let blue = rgb(0x3A6EA5);
    // A square from 4 to 10, its red shadow 6 px (2.5 units) right and down; the mask keeps
    // x < 12, where the shadow (6.5 to 12.5) would reach past.
    let nodes = vec![
        shape(rect(4.0, 4.0, 6.0, 6.0), solid(blue), None)
            .with_shadow(shadow(rgb(0xD9473B), 1.0, 1.0, Vector::new(5.0, 5.0), None))
            .with_mask(catav_draw::display_list::Mask::Shapes(
                vec![shape(rect(0.0, 0.0, 12.0, 40.0), solid(rgb(0)), None)].into(),
            )),
    ];
    let small = render_sized(k, SIDE, SIDE, nodes.clone(), &NoText);
    let large = render_sized(k, 200.0, 172.0, nodes, &NoText);
    let px = |p: &Pixmap, x: f64, y: f64| p.pixel((x * 2.4) as u32, (y * 2.4) as u32).unwrap();
    // The shadow shows below the square, left of the mask's edge…
    let below = px(&small, 8.0, 11.5);
    assert!(
        below.alpha() > 128 && below.red() > below.blue(),
        "{below:?}"
    );
    // …and not past it.
    assert_eq!(px(&small, 12.3, 9.0).alpha(), 0);
    for y in 0..small.height() {
        for x in 0..small.width() {
            assert_eq!(small.pixel(x, y), large.pixel(x, y), "({x}, {y})");
        }
    }
}
