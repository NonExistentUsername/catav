//! The parity harness: catav-snap's scenarios against Swift catsnap's, its `compare` command held
//! to the parity metric, and catsnap's snapshot geometry (map §2.8, §5).

use catav_core::behavior::behavior_catalog::BehaviorCatalog;
use catav_core::geom::Rect;
use catav_draw::layer_ops::{OpTree, decode};
use catav_draw::theme::CatTheme;
use catav_snap::compare::{self, Outcome};
use catav_snap::scenarios;
use catav_snap::snap::{self, OPTIONS, Snapshot};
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

/// `catsnap/Scenarios.swift`'s `galleryThemes()` body, whitespace aside: each fur, each accessory
/// but none, each other eye color, each other keyboard on ginger. If Swift changes it, this test
/// fails until `scenarios::gallery_themes` follows.
const SWIFT_GALLERY_RULE: &str = "var out: [(String, CatTheme)] = [] \
    for fur in FurColor.allCases { out.append((fur.displayName, CatTheme(fur: fur))) } \
    for acc in Accessory.allCases where acc != .none { out.append((acc.displayName, CatTheme(accessory: acc))) } \
    for eyes in EyeColor.allCases where eyes != .gold { out.append((\"\\(eyes.displayName) eyes\", CatTheme(eyes: eyes))) } \
    for kb in KeyboardFinish.allCases where kb != .spaceGray { out.append((kb.displayName, CatTheme(fur: .ginger, keyboard: kb))) } \
    return out";

fn squeeze(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The cases of `enum <name>` in `CatKit/Render/CatTheme.swift`, in order (`allCases`).
fn swift_cases(source: &str, name: &str) -> Vec<String> {
    let body = source
        .split(&format!("enum {name}:"))
        .nth(1)
        .unwrap_or_else(|| panic!("enum {name}"));
    let line = body
        .lines()
        .find_map(|l| l.trim().strip_prefix("case "))
        .unwrap();
    line.split(',').map(|c| c.trim().to_string()).collect()
}

/// `CatTheme.init`'s default for `label: Type = .value`.
fn swift_default(source: &str, label: &str) -> String {
    let (_, rest) = source.split_once(&format!("{label}: ")).unwrap();
    let (_, value) = rest.split_once(" = .").unwrap();
    value.chars().take_while(|c| c.is_alphanumeric()).collect()
}

/// `catav-snap --list-gallery` prints catsnap's gallery looks (`--theme` arguments), in
/// `Scenarios.galleryThemes()`'s order: the rule is Swift's own, read from its source, over
/// the enums' cases as `CatTheme.swift` lists them.
#[test]
fn gallery_list_matches_swift() {
    let scenarios = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../catsnap/Scenarios.swift"
    ))
    .unwrap();
    let body = scenarios
        .split("static func galleryThemes() -> [(String, CatTheme)] {")
        .nth(1)
        .expect("Scenarios.galleryThemes")
        .split("\n    }\n")
        .next()
        .unwrap();
    assert_eq!(squeeze(body), squeeze(SWIFT_GALLERY_RULE));

    let theme = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../CatKit/Render/CatTheme.swift"
    ))
    .unwrap();
    let init = theme.split("public init(fur:").nth(1).unwrap();
    let init = format!("fur:{}", init.split(')').next().unwrap());
    let (fur, eyes, acc, kb) = (
        swift_default(&init, "fur"),
        swift_default(&init, "eyes"),
        swift_default(&init, "accessory"),
        swift_default(&init, "keyboard"),
    );
    assert_eq!(
        (fur.as_str(), eyes.as_str(), acc.as_str(), kb.as_str()),
        ("ink", "gold", "none", "spaceGray")
    );
    let look = |f: &str, e: &str, a: &str, k: &str| format!("{f}:{e}:{a}:{k}");
    let mut expected = vec![];
    for f in swift_cases(&theme, "FurColor") {
        expected.push(look(&f, &eyes, &acc, &kb));
    }
    for a in swift_cases(&theme, "Accessory")
        .iter()
        .filter(|a| **a != "none")
    {
        expected.push(look(&fur, &eyes, a, &kb));
    }
    for e in swift_cases(&theme, "EyeColor")
        .iter()
        .filter(|e| **e != "gold")
    {
        expected.push(look(&fur, e, &acc, &kb));
    }
    for k in swift_cases(&theme, "KeyboardFinish")
        .iter()
        .filter(|k| **k != "spaceGray")
    {
        expected.push(look("ginger", &eyes, &acc, k));
    }
    assert_eq!(expected.len(), 14);

    let out = snap().arg("--list-gallery").output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let listed: Vec<String> = stdout(&out).lines().map(str::to_string).collect();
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

fn run_compare_known(dir: &Path, known: &str, size: &str) -> Output {
    let list = dir.join("known.txt");
    std::fs::write(&list, known).unwrap();
    snap()
        .arg("compare")
        .arg(dir.join("swift"))
        .arg(dir.join("rust"))
        .arg("--diff")
        .arg(dir.join("diff"))
        .args(["--known"])
        .arg(&list)
        .args(["--size", size])
        .output()
        .unwrap()
}

/// A frame on the known-deviations list passes as a known deviation while its worst block stays
/// within its ceiling and its mean passes; worse, it fails, and the list applies to its size
/// only. The summary counts known deviations apart.
#[test]
fn known_deviations_pass_only_within_their_ceiling() {
    let dir = scratch("known");
    let (swift, rust) = (dir.join("swift"), dir.join("rust"));
    let reference = gray(280, 240, 128);
    // One 2×2 block 128 levels off: (a) fails, the mean passes.
    let mut dotted = reference.clone();
    dot(&mut dotted, 100, 100, 2);
    frame(&swift, "clip-01", &dotted, None);
    frame(&rust, "clip-01", &reference, Some(&[]));
    frame(&swift, "fine-01", &reference, None);
    frame(&rust, "fine-01", &reference, Some(&[]));

    let out = run_compare_known(
        &dir,
        "# comment\n\n140 clip-01 128.00\n140 fine-01 3.00\n",
        "140",
    );
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(
        line_for(&text, "clip-01").starts_with("KNOWN clip-01  (a)  worst block 128.00/255"),
        "{text}"
    );
    assert!(
        line_for(&text, "clip-01").contains("within its ceiling 128.00"),
        "{text}"
    );
    assert!(
        line_for(&text, "fine-01").starts_with("PASS fine-01"),
        "{text}"
    );
    assert!(
        text.contains(": 2 frames, 1 pass, 1 known, 0 fail"),
        "{text}"
    );
    assert!(
        text.contains(": known deviations: 2 listed, 1 within its ceiling, 1 passes outright"),
        "{text}"
    );
    // The sheet of a frame that misses the metric is written, known or not, with a zoom on its
    // worst block.
    assert!(dir.join("diff/clip-01.diff.png").exists());
    assert!(dir.join("diff/clip-01.zoom.png").exists());

    let out = run_compare_known(&dir, "140 clip-01 128.00\n", "140");
    assert!(
        stdout(&out).contains(": known deviations: 1, all within ceiling"),
        "{}",
        stdout(&out)
    );

    // Worse than its ceiling: a failure.
    let out = run_compare_known(&dir, "140 clip-01 127.75\n", "140");
    let text = stdout(&out);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(
        line_for(&text, "clip-01").starts_with("FAIL clip-01"),
        "{text}"
    );
    assert!(
        line_for(&text, "clip-01").contains("over its ceiling 127.75"),
        "{text}"
    );
    assert!(
        text.contains(": known deviations: 1 listed, 1 over its ceiling"),
        "{text}"
    );
    // Another size: not on the list.
    let out = run_compare_known(&dir, "140 clip-01 128.00\n", "240");
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));
    assert!(line_for(&stdout(&out), "clip-01").starts_with("FAIL"));

    // A mean that fails (b) fails, whatever the ceiling.
    frame(&rust, "clip-01", &gray(280, 240, 131), Some(&[]));
    let out = run_compare_known(&dir, "140 clip-01 255.00\n", "140");
    assert_eq!(out.status.code(), Some(1), "{}", stdout(&out));

    // A list that doesn't read, or no size to read it at: bad arguments.
    let out = run_compare_known(&dir, "140 clip-01\n", "140");
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    let out = snap()
        .arg("compare")
        .arg(&swift)
        .arg(&rust)
        .arg("--known")
        .arg(dir.join("known.txt"))
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
}

/// The checked-in list holds the controller's rulings and nothing else: the paper clip at rest
/// at 140 pt (Task 8), each frame's worst block at most 33.00.
#[test]
fn checked_in_known_deviations_are_the_rulings() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/known_deviations.txt");
    let text = std::fs::read_to_string(path).unwrap();
    let mut expected = vec![];
    for scene in ["action-batPaperClip", "preview-routines.paperClip"] {
        for n in 2..=5 {
            expected.push((format!("{scene}-{n:02}"), 33.0));
        }
    }
    let at_140 = compare::Known::parse(&text, 140.0).unwrap();
    assert_eq!(at_140.entries(), expected);
    for size in [180.0, 240.0, 320.0] {
        assert!(
            compare::Known::parse(&text, size)
                .unwrap()
                .entries()
                .is_empty()
        );
    }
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

/// `--ops <dir>` writes each captured frame as the full op stream of a fresh `LayerDiff`, named
/// as its PNG would be, beside the sidecar `compare` reads (the same list's text rects and the
/// props) and the view to draw it at; no PNG. Every stream decodes, and the tree an empty
/// executor builds from it is the frame's display list.
#[test]
fn ops_mode_writes_a_stream_per_frame() {
    let dir = scratch("ops");
    let out = snap()
        .args(["--scenario", "idle", "--size", "240", "--ops"])
        .arg(&dir)
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");

    let catalog = BehaviorCatalog::standard();
    let sc = scenarios::named("idle", &catalog).unwrap();
    let snapshot = Snapshot::new(240.0).unwrap();
    let lists = snap::capture_scenario(&sc, CatTheme::INK, &catalog, snapshot, OPTIONS, |v| {
        v.display_list().clone()
    });
    assert_eq!(lists.len(), 12);
    let mut expected = vec![];
    for (i, list) in lists.iter().enumerate() {
        let stem = format!("idle-{:02}", i + 1);
        expected.extend([format!("{stem}.ops"), format!("{stem}.text.json")]);
        let bytes = std::fs::read(dir.join(format!("{stem}.ops"))).unwrap();
        let ops = decode(&bytes).unwrap_or_else(|e| panic!("{stem}: {e}"));
        let mut tree = OpTree::new();
        tree.apply(&ops).unwrap_or_else(|e| panic!("{stem}: {e}"));
        tree.matches(list).unwrap_or_else(|e| panic!("{stem}: {e}"));

        let sidecar = compare::read_sidecar(&dir.join(format!("{stem}.text.json"))).unwrap();
        assert_eq!(
            sidecar.text_rects,
            list.text_rects(snapshot.base()),
            "{stem}"
        );
        // The key labels (shown at 240 pt).
        assert!(!sidecar.text_rects.is_empty(), "{stem}");
        assert_eq!(sidecar.props, Some(vec![]), "{stem}");
        assert_eq!(sidecar.view, Some([240.0, 206.4, 2.0]), "{stem}");
    }
    expected.sort();
    assert_eq!(names(&dir), expected);

    // An action and a preview are named as their PNGs are.
    let dir = scratch("ops-names");
    for scenario in ["action:earTwitch", "preview:idleLife.earTwitch"] {
        let out = snap()
            .args(["--scenario", scenario, "--size", "140", "--ops"])
            .arg(&dir)
            .output()
            .unwrap();
        assert!(out.status.success(), "{scenario}: {out:?}");
    }
    let mut expected = vec![];
    for stem in ["action-earTwitch", "preview-idleLife.earTwitch"] {
        for i in 1..=12 {
            expected.push(format!("{stem}-{i:02}.ops"));
            expected.push(format!("{stem}-{i:02}.text.json"));
        }
    }
    expected.sort();
    assert_eq!(names(&dir), expected);
    let sidecar = compare::read_sidecar(&dir.join("action-earTwitch-01.text.json")).unwrap();
    assert_eq!(sidecar.view, Some([140.0, 120.4, 2.0]));
}

/// The files in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}
