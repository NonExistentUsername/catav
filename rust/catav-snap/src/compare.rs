//! `catav-snap compare <ref_dir> <rust_dir> [--diff <dir>]`: holds every Rust frame to the reference
//! frame of the same name with the parity metric (`catav_draw::parity`, never re-implemented
//! here), masking the text rects of the Rust frame's sidecar. Prints a line per frame, writes a
//! side-by-side sheet (reference | Rust | difference ×4) for each failure, and exits 1 on any failure.
//!
//! Frames are the `<name>-NN.png` files of the two trees (subdirectories included; contact sheets
//! and diff sheets aren't frames). A frame on one side only fails, and so does a Rust frame
//! without its sidecar.
//!
//! The sidecar also names the props the frame shows (its last drawn pose's), so the summary
//! counts the frames without any prop on their own: the gate a renderer without the props' art
//! meets.
//!
//! `--known <list> --size <pt>` reads the known deviations at that size ([`Known`]): a listed
//! frame that misses the metric passes as a known deviation (`KNOWN`) while its worst block stays
//! within the ceiling the list gives it and its mean passes (b). Worse, it fails. The metric
//! itself is never loosened: every other frame is held to it, and the summary counts known
//! deviations apart.

use catav_core::geom::Rect;
use catav_draw::parity::{self, BLOCK_LIMIT, MEAN_LIMIT, ParityResult};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use tiny_skia::Pixmap;

/// How a frame came out.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Compared(ParityResult),
    /// Only the reference has it.
    NoRustFrame,
    /// Only Rust drew it.
    NoReferenceFrame,
    /// The images' sizes (width, height) differ.
    Sizes {
        reference: (u32, u32),
        rust: (u32, u32),
    },
    /// The Rust frame's text rects are missing or unreadable.
    NoTextRects(String),
    /// A PNG couldn't be read.
    Unreadable(String),
}

impl Outcome {
    pub fn passes(&self) -> bool {
        matches!(self, Outcome::Compared(r) if r.passes)
    }
}

#[derive(Clone, Debug)]
pub struct FrameReport {
    /// The frame's path under the compared directories, without `.png`.
    pub name: String,
    pub outcome: Outcome,
    /// The side-by-side sheet written for a comparison that misses the metric.
    pub sheet: Option<PathBuf>,
    /// The props the frame shows, from the Rust sidecar; `None` when it doesn't say.
    pub props: Option<Vec<String>>,
    /// The worst block the known-deviations list allows the frame; `None` when it isn't listed.
    pub ceiling: Option<f64>,
}

/// What a frame's comparison comes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// It meets the metric.
    Pass,
    /// It misses (a) by no more than its known deviation's ceiling, and meets (b).
    Known,
    Fail,
}

impl FrameReport {
    /// The frame shows no prop (its sidecar says so).
    pub fn prop_free(&self) -> bool {
        self.props.as_ref().is_some_and(|p| p.is_empty())
    }

    pub fn verdict(&self) -> Verdict {
        match (&self.outcome, self.ceiling) {
            (Outcome::Compared(r), _) if r.passes => Verdict::Pass,
            (Outcome::Compared(r), Some(c)) if r.mean <= MEAN_LIMIT && r.worst_block <= c => {
                Verdict::Known
            }
            _ => Verdict::Fail,
        }
    }
}

/// The known deviations at one size: frames that miss the parity metric by a margin that
/// was reviewed and accepted, each with the worst block it may show (`tests/known_deviations.txt`). Only a reviewed decision adds a frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Known {
    entries: Vec<(String, f64)>,
}

impl Known {
    /// The list's lines for `size`: `<size> <frame> <ceiling>`, the frame as `compare` names it
    /// and the ceiling in levels of 255. Blank lines and `#` comments are skipped.
    pub fn parse(text: &str, size: f64) -> Result<Known, String> {
        let mut entries = vec![];
        for (n, line) in text.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let bad = || format!("line {}: not `<size> <frame> <ceiling>`: {line}", n + 1);
            let parts: Vec<&str> = line.split_whitespace().collect();
            let [at, frame, ceiling] = parts[..] else {
                return Err(bad());
            };
            let (Ok(at), Ok(ceiling)) = (at.parse::<f64>(), ceiling.parse::<f64>()) else {
                return Err(bad());
            };
            if at == size {
                entries.push((frame.to_string(), ceiling));
            }
        }
        Ok(Known { entries })
    }

    pub fn load(path: &Path, size: f64) -> Result<Known, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Known::parse(&text, size).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The frames listed at this size and their ceilings, in the list's order.
    pub fn entries(&self) -> &[(String, f64)] {
        &self.entries
    }

    pub fn ceiling(&self, frame: &str) -> Option<f64> {
        self.entries
            .iter()
            .find(|(name, _)| name == frame)
            .map(|(_, c)| *c)
    }
}

/// What a Rust frame's sidecar holds.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sidecar {
    /// Where text is drawn, in pixels of the frame's image (masked by the metric).
    pub text_rects: Vec<Rect>,
    /// The ids of the props the frame shows (its pose's props); `None` when not recorded.
    pub props: Option<Vec<String>>,
    /// For a frame written as an op stream (`--ops`), the view to draw it at: `[width, height,
    /// scale]`, its size in points and its pixels per point, as [`Snapshot`] has them. `None` for
    /// a frame drawn here.
    ///
    /// [`Snapshot`]: crate::snap::Snapshot
    pub view: Option<[f64; 3]>,
}

/// Compares every frame of `reference` and `rust`, in name order, writing a sheet into `diff` for
/// each compared frame that fails. Errors only when a directory can't be read or nothing at all
/// is there to compare.
pub fn compare_dirs(
    reference: &Path,
    rust: &Path,
    diff: &Path,
) -> Result<Vec<FrameReport>, String> {
    let reference_frames = frames(reference, diff)?;
    let rust_frames = frames(rust, diff)?;
    if reference_frames.is_empty() && rust_frames.is_empty() {
        return Err(format!(
            "no frames in {} or {}",
            reference.display(),
            rust.display()
        ));
    }
    let mut out = vec![];
    for name in reference_frames.union(&rust_frames) {
        let props = rust_frames
            .contains(name)
            .then(|| read_sidecar(&rust.join(format!("{name}.text.json"))).ok())
            .flatten()
            .and_then(|s| s.props);
        let (outcome, sheet) = if !rust_frames.contains(name) {
            (Outcome::NoRustFrame, None)
        } else if !reference_frames.contains(name) {
            (Outcome::NoReferenceFrame, None)
        } else {
            compare_frame(reference, rust, diff, name)
        };
        out.push(FrameReport {
            name: name.clone(),
            outcome,
            sheet,
            props,
            ceiling: None,
        });
    }
    Ok(out)
}

/// One frame both sides drew: the metric over the Rust frame's text rects, and the sheet when it
/// fails.
fn compare_frame(
    reference: &Path,
    rust: &Path,
    diff: &Path,
    name: &str,
) -> (Outcome, Option<PathBuf>) {
    let png = |dir: &Path| dir.join(format!("{name}.png"));
    let (a, b) = match (load(&png(reference)), load(&png(rust))) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return (Outcome::Unreadable(e), None),
    };
    let (sa, sb) = ((a.width(), a.height()), (b.width(), b.height()));
    if sa != sb {
        return (
            Outcome::Sizes {
                reference: sa,
                rust: sb,
            },
            None,
        );
    }
    let rects = match read_sidecar(&rust.join(format!("{name}.text.json"))) {
        Ok(sidecar) => sidecar.text_rects,
        Err(e) => return (Outcome::NoTextRects(e), None),
    };
    let result = parity::compare(&a, &b, &rects);
    let sheet = if result.passes {
        None
    } else {
        write_zoom(
            &a,
            &b,
            result.worst_at,
            &diff.join(format!("{name}.zoom.png")),
        );
        write_sheet(&a, &b, &diff.join(format!("{name}.diff.png")))
    };
    (Outcome::Compared(result), sheet)
}

fn load(path: &Path) -> Result<Pixmap, String> {
    Pixmap::load_png(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The frames under `dir` (`<name>-NN.png`, NN two or more digits), as paths relative to it
/// without `.png`. `skip` (the diff directory) isn't looked into.
pub fn frames(dir: &Path, skip: &Path) -> Result<BTreeSet<String>, String> {
    let mut out = BTreeSet::new();
    walk(dir, dir, skip, &mut out)?;
    Ok(out)
}

fn walk(root: &Path, dir: &Path, skip: &Path, out: &mut BTreeSet<String>) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        if path.is_dir() {
            if same_file(skip, &path) {
                continue;
            }
            walk(root, &path, skip, out)?;
            continue;
        }
        let Some(stem) = path
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|n| n.strip_suffix(".png"))
        else {
            continue;
        };
        if is_frame(stem) {
            let rel = path
                .parent()
                .unwrap_or(root)
                .strip_prefix(root)
                .unwrap_or(Path::new(""));
            let name = rel.join(stem);
            out.insert(name.to_string_lossy().into_owned());
        }
    }
    Ok(())
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// `<name>-NN`: two-digit frame numbers.
fn is_frame(stem: &str) -> bool {
    stem.rsplit_once('-').is_some_and(|(name, n)| {
        !name.is_empty() && n.len() >= 2 && n.bytes().all(|b| b.is_ascii_digit())
    })
}

/// Reference | Rust | difference (×4, the larger of each color channel's and alpha's, on black),
/// each picture over a light gray so dark fur shows. `None` if the file can't be written.
fn write_sheet(reference: &Pixmap, rust: &Pixmap, path: &Path) -> Option<PathBuf> {
    let (w, h) = (reference.width(), reference.height());
    let mut sheet = Pixmap::new(w * 3, h)?;
    const BACK: u32 = 224;
    let over = |p: &[u8], c: usize| (p[c] as u32 + BACK * (255 - p[3] as u32) / 255).min(255) as u8;
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize * 4;
            let (a, b) = (&reference.data()[i..i + 4], &rust.data()[i..i + 4]);
            let d = |c: usize| (a[c].abs_diff(b[c]) as u32 * 4).min(255) as u8;
            let da = d(3);
            let panels = [
                [over(a, 0), over(a, 1), over(a, 2), 255],
                [over(b, 0), over(b, 1), over(b, 2), 255],
                [d(0).max(da), d(1).max(da), d(2).max(da), 255],
            ];
            for (col, px) in panels.iter().enumerate() {
                let j = (y * w * 3 + col as u32 * w + x) as usize * 4;
                sheet.data_mut()[j..j + 4].copy_from_slice(px);
            }
        }
    }
    std::fs::create_dir_all(path.parent()?).ok()?;
    sheet.save_png(path).ok()?;
    Some(path.to_path_buf())
}

/// The 24 × 24 pixels around the worst block, ten times over: reference | Rust | difference (×4),
/// as [`write_sheet`] draws them, the block outlined in red. Nothing if it can't be written.
fn write_zoom(reference: &Pixmap, rust: &Pixmap, at: (u32, u32), path: &Path) {
    const SIDE: u32 = 24;
    const ZOOM: u32 = 10;
    let (w, h) = (reference.width(), reference.height());
    let x0 = (at.0 + 1)
        .saturating_sub(SIDE / 2)
        .min(w.saturating_sub(SIDE));
    let y0 = (at.1 + 1)
        .saturating_sub(SIDE / 2)
        .min(h.saturating_sub(SIDE));
    let (cw, ch) = (SIDE.min(w), SIDE.min(h));
    let gap = ZOOM / 2;
    let Some(mut out) = Pixmap::new(3 * cw * ZOOM + 2 * gap, ch * ZOOM) else {
        return;
    };
    out.fill(tiny_skia::Color::WHITE);
    const BACK: u32 = 224;
    let over = |p: &[u8], c: usize| (p[c] as u32 + BACK * (255 - p[3] as u32) / 255).min(255) as u8;
    let ow = out.width();
    // The worst block's edge pixels (in zoomed units) are drawn red.
    let (bx, by) = (at.0.wrapping_sub(x0), at.1.wrapping_sub(y0));
    let inside = |v: u32, from: u32| v >= from * ZOOM && v < (from + 2) * ZOOM;
    let edge = |v: u32, from: u32| v == from * ZOOM || v == (from + 2) * ZOOM - 1;
    for y in 0..ch {
        for x in 0..cw {
            let i = ((y0 + y) * w + x0 + x) as usize * 4;
            let (a, b) = (&reference.data()[i..i + 4], &rust.data()[i..i + 4]);
            let d = |c: usize| (a[c].abs_diff(b[c]) as u32 * 4).min(255) as u8;
            let da = d(3);
            let panels = [
                [over(a, 0), over(a, 1), over(a, 2), 255],
                [over(b, 0), over(b, 1), over(b, 2), 255],
                [d(0).max(da), d(1).max(da), d(2).max(da), 255],
            ];
            for (col, px) in panels.iter().enumerate() {
                for dy in 0..ZOOM {
                    for dx in 0..ZOOM {
                        let (zx, zy) = (x * ZOOM + dx, y * ZOOM + dy);
                        let red =
                            inside(zx, bx) && inside(zy, by) && (edge(zx, bx) || edge(zy, by));
                        let px = if red { [230, 30, 30, 255] } else { *px };
                        let j = (zy * ow + col as u32 * (cw * ZOOM + gap) + zx) as usize * 4;
                        out.data_mut()[j..j + 4].copy_from_slice(&px);
                    }
                }
            }
        }
    }
    if let Some(dir) = path.parent()
        && std::fs::create_dir_all(dir).is_ok()
    {
        let _ = out.save_png(path);
    }
}

/// The sidecar as it is on disk: `{"text_rects": [[x, y, w, h], …], "props": ["id", …], "view":
/// [w, h, scale]}`, rects in pixels of the frame's image. `props` and `view` are left out when
/// not known.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SidecarFile {
    text_rects: Vec<[f64; 4]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    props: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    view: Option<[f64; 3]>,
}

/// The layout the Mac's parity probe and the committed samples have: `", "` between items,
/// `": "` after keys, and numbers the way Rust prints them (`12`, not `12.0`).
struct SidecarFormat;

impl serde_json::ser::Formatter for SidecarFormat {
    fn write_f64<W: ?Sized + std::io::Write>(&mut self, w: &mut W, v: f64) -> std::io::Result<()> {
        write!(w, "{v}")
    }

    fn begin_array_value<W: ?Sized + std::io::Write>(
        &mut self,
        w: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        if first { Ok(()) } else { w.write_all(b", ") }
    }

    fn begin_object_key<W: ?Sized + std::io::Write>(
        &mut self,
        w: &mut W,
        first: bool,
    ) -> std::io::Result<()> {
        if first { Ok(()) } else { w.write_all(b", ") }
    }

    fn begin_object_value<W: ?Sized + std::io::Write>(&mut self, w: &mut W) -> std::io::Result<()> {
        w.write_all(b": ")
    }
}

/// Writes the sidecar. Rects that aren't finite are left out (they mask nothing); a view that
/// isn't finite isn't written.
pub fn write_sidecar(path: &Path, sidecar: &Sidecar) -> std::io::Result<()> {
    let file = SidecarFile {
        text_rects: sidecar
            .text_rects
            .iter()
            .map(|r| [r.origin.x, r.origin.y, r.size.width, r.size.height])
            .filter(|v| v.iter().all(|x| x.is_finite()))
            .collect(),
        props: sidecar.props.clone(),
        view: sidecar.view.filter(|v| v.iter().all(|x| x.is_finite())),
    };
    let mut bytes = vec![];
    let mut out = serde_json::Serializer::with_formatter(&mut bytes, SidecarFormat);
    serde::Serialize::serialize(&file, &mut out).map_err(std::io::Error::from)?;
    bytes.push(b'\n');
    std::fs::write(path, bytes)
}

/// A sidecar with text rects only.
pub fn write_text_rects(path: &Path, rects: &[Rect]) -> std::io::Result<()> {
    write_sidecar(
        path,
        &Sidecar {
            text_rects: rects.to_vec(),
            ..Sidecar::default()
        },
    )
}

/// Reads what [`write_sidecar`] wrote.
pub fn read_sidecar(path: &Path) -> Result<Sidecar, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    parse_sidecar(&text).ok_or_else(|| format!("{}: not a text-rects sidecar", path.display()))
}

/// The text rects of what [`write_sidecar`] wrote.
pub fn read_text_rects(path: &Path) -> Result<Vec<Rect>, String> {
    read_sidecar(path).map(|s| s.text_rects)
}

fn parse_sidecar(text: &str) -> Option<Sidecar> {
    let file: SidecarFile = serde_json::from_str(text).ok()?;
    Some(Sidecar {
        text_rects: file
            .text_rects
            .iter()
            .map(|v| Rect::new(v[0], v[1], v[2], v[3]))
            .collect(),
        props: file.props,
        view: file.view,
    })
}

#[cfg(test)]
fn parse_text_rects(text: &str) -> Option<Vec<Rect>> {
    parse_sidecar(text).map(|s| s.text_rects)
}

/// The line printed for a frame: `PASS`/`KNOWN`/`FAIL`, the name, the numbers or what went
/// wrong.
pub fn describe(f: &FrameReport) -> String {
    match &f.outcome {
        Outcome::Compared(r) => {
            let verdict = match f.verdict() {
                Verdict::Pass => "PASS",
                Verdict::Known => "KNOWN",
                Verdict::Fail => "FAIL",
            };
            let mut line = format!("{verdict} {}  ", f.name);
            // Which of the metric's tests failed: (a) a block, (b) the mean.
            let failed: Vec<&str> = [
                (r.worst_block > BLOCK_LIMIT, "a"),
                (r.mean > MEAN_LIMIT, "b"),
            ]
            .iter()
            .filter(|(failed, _)| *failed)
            .map(|(_, c)| *c)
            .collect();
            if !failed.is_empty() {
                let _ = write!(line, "({})  ", failed.join(","));
            }
            let _ = write!(
                line,
                "worst block {:.2}/255 at {:?}  mean {:.3}/255",
                r.worst_block, r.worst_at, r.mean
            );
            if let Some(c) = f.ceiling {
                let note = match f.verdict() {
                    Verdict::Pass => "a known deviation, passing outright".to_string(),
                    Verdict::Known => format!("a known deviation, within its ceiling {c:.2}"),
                    Verdict::Fail if r.worst_block > c => {
                        format!("a known deviation, over its ceiling {c:.2}")
                    }
                    Verdict::Fail => format!("a known deviation (ceiling {c:.2}) missing (b)"),
                };
                let _ = write!(line, "  {note}");
            }
            if let Some(props) = f.props.as_ref().filter(|p| !p.is_empty()) {
                let _ = write!(line, "  props: {}", props.join(","));
            }
            if let Some(sheet) = &f.sheet {
                let _ = write!(line, "  -> {}", sheet.display());
            }
            line
        }
        Outcome::NoRustFrame => format!("FAIL {}  no Rust frame", f.name),
        Outcome::NoReferenceFrame => format!("FAIL {}  no reference frame", f.name),
        Outcome::Sizes { reference, rust } => format!(
            "FAIL {}  sizes differ: reference {}×{}, Rust {}×{}",
            f.name, reference.0, reference.1, rust.0, rust.1
        ),
        Outcome::NoTextRects(e) => format!("FAIL {}  no text rects: {e}", f.name),
        Outcome::Unreadable(e) => format!("FAIL {}  unreadable: {e}", f.name),
    }
}

/// `compare <ref_dir> <rust_dir> [--diff <dir>] [--known <list> --size <pt>]` (`args` after
/// `compare`). Returns the exit code: 0 when every frame passes or is a known deviation within
/// its ceiling, 1 when any fails, 2 on bad arguments, an unreadable list or nothing to compare.
pub fn run(args: &[String]) -> i32 {
    let mut dirs = vec![];
    let (mut diff, mut known, mut size) = (None, None, None);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--diff" => diff = args.get(i + 1).map(PathBuf::from),
            "--known" => known = args.get(i + 1).map(PathBuf::from),
            "--size" => size = args.get(i + 1).cloned(),
            _ => {
                dirs.push(PathBuf::from(&args[i]));
                i += 1;
                continue;
            }
        }
        i += 2;
    }
    let usage = "usage: catav-snap compare <ref_dir> <rust_dir> [--diff <dir>] \
                 [--known <list> --size <pt>]";
    let [reference, rust] = &dirs[..] else {
        eprintln!("{usage}");
        return 2;
    };
    let known = match (known, size) {
        (None, None) => Known::default(),
        (Some(list), Some(size)) => match size.parse::<f64>() {
            Ok(size) => match Known::load(&list, size) {
                Ok(k) => k,
                Err(e) => {
                    eprintln!("catav-snap compare: {e}");
                    return 2;
                }
            },
            Err(_) => {
                eprintln!("catav-snap compare: --size {size} isn't a size in points");
                return 2;
            }
        },
        _ => {
            eprintln!("{usage}");
            return 2;
        }
    };
    let diff = diff.unwrap_or_else(|| rust.join("diff"));
    let mut report = match compare_dirs(reference, rust, &diff) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("catav-snap compare: {e}");
            return 2;
        }
    };
    for f in &mut report {
        f.ceiling = known.ceiling(&f.name);
    }
    for f in &report {
        println!("{}", describe(f));
    }
    for line in summary(&rust.display().to_string(), &report) {
        println!("{line}");
    }
    let failed = report
        .iter()
        .filter(|f| f.verdict() == Verdict::Fail)
        .count();
    if failed == 0 { 0 } else { 1 }
}

/// The closing lines: every frame, then the frames without props and those with props (or
/// whose sidecar doesn't say), each as `N frames, P pass, F fail` (`K known` before the
/// failures when there are known deviations), then how the listed frames came out.
pub fn summary(dir: &str, report: &[FrameReport]) -> Vec<String> {
    let of =
        |frames: &[&FrameReport], v: Verdict| frames.iter().filter(|f| f.verdict() == v).count();
    let count = |frames: &[&FrameReport]| {
        let known = of(frames, Verdict::Known);
        let known = if known > 0 {
            format!("{known} known, ")
        } else {
            String::new()
        };
        format!(
            "{} frames, {} pass, {known}{} fail",
            frames.len(),
            of(frames, Verdict::Pass),
            of(frames, Verdict::Fail)
        )
    };
    let all: Vec<&FrameReport> = report.iter().collect();
    let (free, rest): (Vec<&FrameReport>, Vec<&FrameReport>) =
        report.iter().partition(|f| f.prop_free());
    let listed: Vec<&FrameReport> = report.iter().filter(|f| f.ceiling.is_some()).collect();
    let (within, outright) = (of(&listed, Verdict::Known), of(&listed, Verdict::Pass));
    let over = of(&listed, Verdict::Fail);
    let known = if listed.is_empty() {
        "none".to_string()
    } else if within == listed.len() {
        format!("{within}, all within ceiling")
    } else {
        let mut s = format!("{} listed", listed.len());
        let one = |n: usize, its: &str, their: &str| if n == 1 { its } else { their }.to_string();
        if within > 0 {
            let _ = write!(
                s,
                ", {within} {}",
                one(within, "within its ceiling", "within their ceilings")
            );
        }
        if over > 0 {
            let _ = write!(
                s,
                ", {over} {}",
                one(over, "over its ceiling", "over their ceilings")
            );
        }
        if outright > 0 {
            let _ = write!(
                s,
                ", {outright} {}",
                one(outright, "passes outright", "pass outright")
            );
        }
        s
    };
    vec![
        format!("{dir}: {}", count(&all)),
        format!("{dir}: prop-free: {}", count(&free)),
        format!("{dir}: with props: {}", count(&rest)),
        format!("{dir}: known deviations: {known}"),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecars_read_back_what_was_written() {
        let dir = std::env::temp_dir().join(format!("catav-snap-sidecar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a-01.text.json");
        let rects = [
            Rect::new(1.5, -0.25, 1e-7, 1234.0625),
            Rect::new(0.1 + 0.2, 2.0 / 3.0, 0.0, 7.0),
        ];
        write_text_rects(
            &path,
            &[rects[0], Rect::new(f64::NAN, 0.0, 1.0, 1.0), rects[1]],
        )
        .unwrap();
        assert_eq!(read_text_rects(&path).unwrap(), rects);
        write_text_rects(&path, &[]).unwrap();
        assert_eq!(read_text_rects(&path).unwrap(), vec![]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sidecars_carry_the_props_and_view() {
        let dir = std::env::temp_dir().join(format!("catav-snap-props-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a-01.text.json");
        for props in [
            None,
            Some(vec![]),
            Some(vec!["santaHat".to_string(), "garland".into()]),
        ] {
            for view in [None, Some([240.0, 240.0 * 172.0 / 200.0, 2.0])] {
                let sidecar = Sidecar {
                    text_rects: vec![Rect::new(1.0, 2.0, 3.0, 4.0)],
                    props: props.clone(),
                    view,
                };
                write_sidecar(&path, &sidecar).unwrap();
                assert_eq!(read_sidecar(&path).unwrap(), sidecar);
            }
        }
        // A view that isn't finite isn't written.
        let sidecar = Sidecar {
            view: Some([f64::NAN, 1.0, 2.0]),
            ..Sidecar::default()
        };
        write_sidecar(&path, &sidecar).unwrap();
        assert_eq!(read_sidecar(&path).unwrap(), Sidecar::default());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            parse_sidecar("{\"text_rects\": [], \"props\": [\"a\",\"b\"]}").map(|s| s.props),
            Some(Some(vec!["a".to_string(), "b".to_string()]))
        );
        for bad in [
            "{\"text_rects\": [], \"props\": [\"a\",]}",
            "{\"text_rects\": [], \"props\": [a]}",
            "{\"text_rects\": [], \"prop\": []}",
            "{\"text_rects\": [], \"view\": [1, 2]}",
            "{\"text_rects\": [], \"props\": [], \"props\": []}",
            "{\"text_rects\": [], \"props\": [],}",
        ] {
            assert_eq!(parse_sidecar(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_summary_counts_prop_free_frames_apart() {
        let pass = Outcome::Compared(ParityResult {
            passes: true,
            worst_block: 0.0,
            worst_at: (0, 0),
            mean: 0.0,
        });
        let frame = |name: &str, outcome: &Outcome, props: Option<Vec<String>>| FrameReport {
            name: name.into(),
            outcome: outcome.clone(),
            sheet: None,
            props,
            ceiling: None,
        };
        let report = [
            frame("a-01", &pass, Some(vec![])),
            frame("a-02", &Outcome::NoRustFrame, None),
            frame("a-03", &Outcome::NoReferenceFrame, Some(vec![])),
            frame("b-01", &pass, Some(vec!["teaMug".into()])),
        ];
        assert_eq!(
            summary("d", &report),
            vec![
                "d: 4 frames, 2 pass, 2 fail",
                "d: prop-free: 2 frames, 1 pass, 1 fail",
                "d: with props: 2 frames, 1 pass, 1 fail",
                "d: known deviations: none",
            ]
        );
        assert!(describe(&report[3]).contains("props: teaMug"));
        assert!(!describe(&report[0]).contains("props"));
    }

    #[test]
    fn malformed_sidecars_are_refused() {
        for bad in [
            "",
            "{}",
            "{\"text_rects\": [[1, 2, 3]]}",
            "{\"text_rects\": [[1, 2, 3, 4],]}",
            "{\"text_rects\": [[1, 2, 3, 4]]} x",
            "{\"text_rects\": [[1, 2, 3, NaN]]}",
        ] {
            assert_eq!(parse_text_rects(bad), None, "{bad:?}");
        }
        assert_eq!(
            parse_text_rects(" {\"text_rects\":[[1,2,3,4],[5e-1, 6, 7, 8]]}\n"),
            Some(vec![
                Rect::new(1.0, 2.0, 3.0, 4.0),
                Rect::new(0.5, 6.0, 7.0, 8.0)
            ])
        );
    }

    #[test]
    fn the_sidecar_format_is_unchanged() {
        let sample = Sidecar {
            text_rects: vec![
                Rect::new(12.0, 30.0, 96.0, 18.0),
                Rect::new(0.5, 1.25, 33.333333333333336, 0.1 + 0.2),
                Rect::new(-4.0, 0.0, 1e-7, 123456789.0),
            ],
            props: Some(vec!["santaHat".to_string(), "teaMug".into()]),
            view: Some([390.0, 844.0, 2.625]),
        };
        let bytes = include_str!("../tests/data/sidecar_sample.json");
        let path =
            std::env::temp_dir().join(format!("catav-snap-format-{}.json", std::process::id()));
        write_sidecar(&path, &sample).unwrap();
        let written = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(written, bytes);
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(read_sidecar(&path).unwrap(), sample);
        let _ = std::fs::remove_file(&path);

        // Without props or view, and with no rects at all.
        let bare = Sidecar::default();
        write_sidecar(&path, &bare).unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\"text_rects\": []}\n"
        );
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn frames_are_numbered_pngs() {
        assert!(is_frame("idle-01"));
        assert!(is_frame("preview-sleep.wake-12"));
        assert!(is_frame("tea-123"));
        assert!(!is_frame("idle-sheet"));
        assert!(!is_frame("idle-1"));
        assert!(!is_frame("-01"));
        assert!(!is_frame("idle-01.diff"));
    }
}
