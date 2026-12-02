//! The parity harness: catav-snap's scenarios against Swift catsnap's, its `compare` command held
//! to the parity metric, and catsnap's snapshot geometry (map §2.8, §5).

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::geom::Rect;
use catav_snap::compare::{self, Outcome};
use catav_snap::snap::Snapshot;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tiny_skia::Pixmap;

fn snap() -> Command {
    Command::new(env!("CARGO_BIN_EXE_catav-snap"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8(out.stdout.clone()).unwrap()
}

/// A fresh directory under the test target's scratch space.
fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("harness")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The names `Scenarios.named(_:)` switches on, in the file's order.
fn swift_scenario_names() -> Vec<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../catsnap/Scenarios.swift");
    let source = std::fs::read_to_string(path).expect("catsnap/Scenarios.swift");
    let body = source
        .split("static func named(")
        .nth(1)
        .expect("Scenarios.named")
        .split("default:")
        .next()
        .unwrap();
    let mut names = Vec::new();
    for line in body.lines() {
        // `case "a", "b":   // a comment: maybe with colons`
        let Some(mut rest) = line.trim().strip_prefix("case ") else {
            continue;
        };
        while let Some(quoted) = rest.strip_prefix('"') {
            let end = quoted.find('"').unwrap();
            names.push(quoted[..end].to_string());
            rest = quoted[end + 1..].trim_start();
            match rest.strip_prefix(',') {
                Some(next) => rest = next.trim_start(),
                None => break,
            }
        }
    }
    names
}

/// Swift's standard catalog's activities: catsnap takes `action:<name>` for each.
const SWIFT_ACTIVITIES: [&str; 18] = [
    "wave",
    "holdSparkler",
    "eatPopcorn",
    "refillPopcorn",
    "sipTea",
    "refillTea",
    "stretch",
    "earTwitch",
    "groom",
    "sitShift",
    "lookAround",
    "yawn",
    "tailCurl",
    "slowBlink",
    "eatMeal",
    "wash",
    "batPaperClip",
    "litterTrip",
];

#[test]
fn scenario_list_matches_swift() {
    let out = snap().arg("--list").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let listed: Vec<String> = stdout(&out).lines().map(str::to_string).collect();

    let named = swift_scenario_names();
    assert_eq!(named.len(), 31, "{named:?}");
    let catalog = BehaviorCatalog::standard();
    let activities: Vec<&str> = catalog.activities().iter().map(|a| a.name).collect();
    let mut sorted = activities.clone();
    sorted.sort();
    let mut swift = SWIFT_ACTIVITIES.to_vec();
    swift.sort();
    assert_eq!(sorted, swift, "the catalog's activities are Swift's 18");
    let mut previews = Vec::new();
    for module in catalog.modules() {
        for preview in module.previews() {
            previews.push(format!("preview:{}.{}", module.id(), preview.id));
        }
    }
    assert_eq!(previews.len(), 42);

    let expected: Vec<String> = named
        .into_iter()
        .chain(activities.iter().map(|a| format!("action:{a}")))
        .chain(previews)
        .collect();
    assert_eq!(listed, expected);
}

fn gray(w: u32, h: u32, v: u8) -> Pixmap {
    let mut p = Pixmap::new(w, h).unwrap();
    for px in p.data_mut().chunks_mut(4) {
        px.copy_from_slice(&[v, v, v, 255]);
    }
    p
}

/// `p` with every channel but alpha moved by at most one level.
fn noisy(p: &Pixmap) -> Pixmap {
    let mut out = p.clone();
    for (i, px) in out.data_mut().chunks_mut(4).enumerate() {
        for (c, v) in px.iter_mut().take(3).enumerate() {
            let step = (i * 7 + c * 13) % 3;
            *v = (*v as usize + step).saturating_sub(1).min(255) as u8;
        }
    }
    out
}

fn dot(p: &mut Pixmap, x0: u32, y0: u32, size: u32) {
    let w = p.width();
    for y in y0..y0 + size {
        for x in x0..x0 + size {
            let i = (y * w + x) as usize * 4;
            p.data_mut()[i..i + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
    }
}

/// Writes a frame as catsnap names it, with its text-rect sidecar when `text` is given (Rust's
/// side writes one, Swift's doesn't).
fn frame(dir: &Path, name: &str, image: &Pixmap, text: Option<&[Rect]>) {
    std::fs::create_dir_all(dir).unwrap();
    image.save_png(dir.join(format!("{name}.png"))).unwrap();
    if let Some(rects) = text {
        compare::write_text_rects(&dir.join(format!("{name}.text.json")), rects).unwrap();
    }
}

fn run_compare(dir: &Path) -> Output {
    snap()
        .arg("compare")
        .arg(dir.join("swift"))
        .arg(dir.join("rust"))
        .arg("--diff")
        .arg(dir.join("diff"))
        .output()
        .unwrap()
}

/// The line `compare` prints for `name`.
fn line_for<'a>(text: &'a str, name: &str) -> &'a str {
    text.lines()
        .find(|l| l.split_whitespace().nth(1) == Some(name))
        .unwrap_or_else(|| panic!("no line for {name} in:\n{text}"))
}

#[test]
fn metric_accepts_noise_and_rejects_a_missing_shape() {
    let dir = scratch("metric");
    let (swift, rust) = (dir.join("swift"), dir.join("rust"));
    let reference = gray(280, 240, 128);
    frame(&swift, "noise-01", &reference, None);
    frame(&rust, "noise-01", &noisy(&reference), Some(&[]));
    let out = run_compare(&dir);
    assert!(out.status.success(), "{}", stdout(&out));
    assert!(line_for(&stdout(&out), "noise-01").starts_with("PASS"));

    // A 3×3 px dot the Rust render lacks: a whole 2×2 block is off by 128 levels.
    let mut dotted = reference.clone();
    dot(&mut dotted, 101, 101, 3);
    frame(&swift, "dot-01", &dotted, None);
    frame(&rust, "dot-01", &reference, Some(&[]));
    let out = run_compare(&dir);
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));
    let text = stdout(&out);
    assert!(line_for(&text, "noise-01").starts_with("PASS"), "{text}");
    assert!(
        line_for(&text, "dot-01").starts_with("FAIL dot-01  (a)  worst block 128.00/255"),
        "{text}"
    );
    assert!(dir.join("diff/dot-01.diff.png").exists());
    assert!(!dir.join("diff/noise-01.diff.png").exists());

    let report = compare::compare_dirs(&swift, &rust, &dir.join("diff")).unwrap();
    let dot_result = report
        .iter()
        .find(|f| f.name == "dot-01")
        .and_then(|f| match f.outcome {
            Outcome::Compared(r) => Some(r),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        (dot_result.worst_block, dot_result.worst_at),
        (128.0, (102, 102))
    );
    assert!(dot_result.mean <= 1.5, "(a) alone fails it: {dot_result:?}");
}

#[test]
fn text_rects_are_masked() {
    let dir = scratch("text");
    let (swift, rust) = (dir.join("swift"), dir.join("rust"));
    let reference = gray(280, 240, 128);
    let mut label = reference.clone();
    dot(&mut label, 101, 101, 3);
    frame(&swift, "label-01", &label, None);
    // The label's rect in pixels: the dot, with the metric's 1 px margin to spare.
    frame(
        &rust,
        "label-01",
        &reference,
        Some(&[Rect::new(101.0, 101.0, 3.0, 3.0)]),
    );
    let out = run_compare(&dir);
    assert!(out.status.success(), "{}", stdout(&out));
    assert!(line_for(&stdout(&out), "label-01").starts_with("PASS"));

    // Without the rect the same difference fails.
    frame(&rust, "label-01", &reference, Some(&[]));
    let out = run_compare(&dir);
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));
}

#[test]
fn missing_and_extra_frames_fail() {
    let dir = scratch("missing");
    let (swift, rust) = (dir.join("swift"), dir.join("rust"));
    let image = gray(8, 8, 50);
    frame(&swift, "idle-01", &image, None);
    frame(&swift, "idle-02", &image, None);
    frame(&rust, "idle-01", &image, Some(&[]));
    frame(&rust, "idle-03", &image, Some(&[]));
    // A frame without its sidecar can't be masked.
    frame(&swift, "typing-01", &image, None);
    frame(&rust, "typing-01", &image, None);
    // Contact sheets aren't frames.
    frame(&swift, "idle-sheet", &image, None);
    // An off-by-one crop.
    frame(&swift, "tall-01", &gray(8, 9, 50), None);
    frame(&rust, "tall-01", &image, Some(&[]));
    let out = run_compare(&dir);
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));
    let text = stdout(&out);
    assert!(line_for(&text, "idle-01").starts_with("PASS"), "{text}");
    assert!(line_for(&text, "idle-02").starts_with("FAIL"), "{text}");
    assert!(line_for(&text, "idle-03").starts_with("FAIL"), "{text}");
    assert!(line_for(&text, "typing-01").starts_with("FAIL"), "{text}");
    assert!(
        line_for(&text, "tall-01").ends_with("sizes differ: Swift 8×9, Rust 8×8"),
        "{text}"
    );
    assert!(!text.contains("idle-sheet"), "{text}");
}

#[test]
fn pixel_size_and_offset_match_catsnap() {
    for (size, width, height, offset) in [
        (140.0, 280, 240, 0.8),
        (180.0, 360, 309, 0.6),
        (240.0, 480, 412, 0.8),
        (360.0, 720, 619, 0.2),
    ] {
        let s = Snapshot::new(size).unwrap();
        assert_eq!((s.width, s.height), (width, height), "size {size}");
        assert!((s.offset - offset).abs() < 1e-9, "size {size}: {s:?}");
        // Bottom-aligned: the canvas's bottom-right corner is the image's, and its top edge is
        // `offset` rows above the image.
        let mut corners = [
            tiny_skia::Point::from_xy(200.0, 172.0),
            tiny_skia::Point::from_xy(0.0, 0.0),
        ];
        s.base().map_points(&mut corners);
        assert!((corners[0].x - width as f32).abs() < 1e-3, "{corners:?}");
        assert!((corners[0].y - height as f32).abs() < 1e-3, "{corners:?}");
        assert!((corners[1].y + offset as f32).abs() < 1e-4, "{corners:?}");
    }
    assert!(Snapshot::new(0.0).is_none());
}

#[test]
fn frames_are_named_like_catsnaps() {
    let dir = scratch("names");
    for scenario in ["idle", "action:earTwitch", "preview:idleLife.earTwitch"] {
        let out = snap()
            .args(["--scenario", scenario, "--size", "140", "--out"])
            .arg(&dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{scenario}: {out:?}");
    }
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    let mut expected = Vec::new();
    for stem in ["action-earTwitch", "idle", "preview-idleLife.earTwitch"] {
        for i in 1..=12 {
            expected.push(format!("{stem}-{i:02}.png"));
            expected.push(format!("{stem}-{i:02}.text.json"));
        }
    }
    expected.sort();
    assert_eq!(names, expected);
    let image = Pixmap::load_png(dir.join("idle-01.png")).unwrap();
    assert_eq!((image.width(), image.height()), (280, 240));

    let out = snap()
        .args(["--scenario", "nope", "--out"])
        .arg(&dir)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
}
