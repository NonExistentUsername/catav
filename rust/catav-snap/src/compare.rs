//! `catav-snap compare <swift_dir> <rust_dir> [--diff <dir>]`: holds every Rust frame to the Swift
//! frame of the same name with the parity metric (`catav_draw::parity`, never re-implemented
//! here), masking the text rects of the Rust frame's sidecar. Prints a line per frame, writes a
//! side-by-side sheet (Swift | Rust | difference ×4) for each failure, and exits 1 on any failure.
//!
//! Frames are the `<name>-NN.png` files of the two trees (subdirectories included; contact sheets
//! and diff sheets aren't frames). A frame on one side only fails, and so does a Rust frame
//! without its sidecar.
//!
//! The sidecar also names the props the frame shows (its last drawn pose's), so the summary
//! counts the frames without any prop on their own: the gate a renderer without the props' art
//! meets.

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
    /// Only Swift drew it.
    NoRustFrame,
    /// Only Rust drew it.
    NoSwiftFrame,
    /// The images' sizes (width, height) differ.
    Sizes {
        swift: (u32, u32),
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
    /// The side-by-side sheet written for a failed comparison.
    pub sheet: Option<PathBuf>,
    /// The props the frame shows, from the Rust sidecar; `None` when it doesn't say.
    pub props: Option<Vec<String>>,
}

impl FrameReport {
    /// The frame shows no prop (its sidecar says so).
    pub fn prop_free(&self) -> bool {
        self.props.as_ref().is_some_and(|p| p.is_empty())
    }
}

/// What a Rust frame's sidecar holds.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Sidecar {
    /// Where text is drawn, in pixels of the frame's image (masked by the metric).
    pub text_rects: Vec<Rect>,
    /// The ids of the props the frame shows (its pose's props); `None` when not recorded.
    pub props: Option<Vec<String>>,
}

/// Compares every frame of `swift` and `rust`, in name order, writing a sheet into `diff` for
/// each compared frame that fails. Errors only when a directory can't be read or nothing at all
/// is there to compare.
pub fn compare_dirs(swift: &Path, rust: &Path, diff: &Path) -> Result<Vec<FrameReport>, String> {
    let swift_frames = frames(swift, diff)?;
    let rust_frames = frames(rust, diff)?;
    if swift_frames.is_empty() && rust_frames.is_empty() {
        return Err(format!(
            "no frames in {} or {}",
            swift.display(),
            rust.display()
        ));
    }
    let mut out = vec![];
    for name in swift_frames.union(&rust_frames) {
        let props = rust_frames
            .contains(name)
            .then(|| read_sidecar(&rust.join(format!("{name}.text.json"))).ok())
            .flatten()
            .and_then(|s| s.props);
        let (outcome, sheet) = if !rust_frames.contains(name) {
            (Outcome::NoRustFrame, None)
        } else if !swift_frames.contains(name) {
            (Outcome::NoSwiftFrame, None)
        } else {
            compare_frame(swift, rust, diff, name)
        };
        out.push(FrameReport {
            name: name.clone(),
            outcome,
            sheet,
            props,
        });
    }
    Ok(out)
}

/// One frame both sides drew: the metric over the Rust frame's text rects, and the sheet when it
/// fails.
fn compare_frame(swift: &Path, rust: &Path, diff: &Path, name: &str) -> (Outcome, Option<PathBuf>) {
    let png = |dir: &Path| dir.join(format!("{name}.png"));
    let (a, b) = match (load(&png(swift)), load(&png(rust))) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return (Outcome::Unreadable(e), None),
    };
    let (sa, sb) = ((a.width(), a.height()), (b.width(), b.height()));
    if sa != sb {
        return (
            Outcome::Sizes {
                swift: sa,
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
        write_sheet(&a, &b, &diff.join(format!("{name}.diff.png")))
    };
    (Outcome::Compared(result), sheet)
}

fn load(path: &Path) -> Result<Pixmap, String> {
    Pixmap::load_png(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The frames under `dir` (`<name>-NN.png`, NN two or more digits), as paths relative to it
/// without `.png`. `skip` (the diff directory) isn't looked into.
fn frames(dir: &Path, skip: &Path) -> Result<BTreeSet<String>, String> {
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

/// `<name>-NN`: catsnap's `%02d` frame numbers.
fn is_frame(stem: &str) -> bool {
    stem.rsplit_once('-').is_some_and(|(name, n)| {
        !name.is_empty() && n.len() >= 2 && n.bytes().all(|b| b.is_ascii_digit())
    })
}

/// Swift | Rust | difference (×4, the larger of each color channel's and alpha's, on black),
/// each picture over a light gray so dark fur shows. `None` if the file can't be written.
fn write_sheet(swift: &Pixmap, rust: &Pixmap, path: &Path) -> Option<PathBuf> {
    let (w, h) = (swift.width(), swift.height());
    let mut sheet = Pixmap::new(w * 3, h)?;
    const BACK: u32 = 224;
    let over = |p: &[u8], c: usize| (p[c] as u32 + BACK * (255 - p[3] as u32) / 255).min(255) as u8;
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize * 4;
            let (a, b) = (&swift.data()[i..i + 4], &rust.data()[i..i + 4]);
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

/// The sidecar: `{"text_rects": [[x, y, w, h], …], "props": ["id", …]}`, pixels in the frame's
/// image. Rects that aren't finite are left out (they mask nothing); `props` is written when
/// known.
pub fn write_sidecar(path: &Path, sidecar: &Sidecar) -> std::io::Result<()> {
    let mut s = String::from("{\"text_rects\": [");
    let mut first = true;
    for r in &sidecar.text_rects {
        let v = [r.origin.x, r.origin.y, r.size.width, r.size.height];
        if !v.iter().all(|x| x.is_finite()) {
            continue;
        }
        if !first {
            s.push_str(", ");
        }
        first = false;
        let _ = write!(s, "[{}, {}, {}, {}]", v[0], v[1], v[2], v[3]);
    }
    s.push(']');
    if let Some(props) = &sidecar.props {
        s.push_str(", \"props\": [");
        for (i, p) in props.iter().enumerate() {
            if i > 0 {
                s.push_str(", ");
            }
            // Prop ids are plain names; anything that would need escaping is dropped.
            let id: String = p.chars().filter(|c| *c != '"' && *c != '\\').collect();
            let _ = write!(s, "\"{id}\"");
        }
        s.push(']');
    }
    s.push_str("}\n");
    std::fs::write(path, s)
}

/// A sidecar with text rects only.
pub fn write_text_rects(path: &Path, rects: &[Rect]) -> std::io::Result<()> {
    write_sidecar(
        path,
        &Sidecar {
            text_rects: rects.to_vec(),
            props: None,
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
    let mut p = Parser { s: text.as_bytes() };
    p.eat(b'{')?;
    p.eat_str("\"text_rects\"")?;
    p.eat(b':')?;
    p.eat(b'[')?;
    let mut rects = vec![];
    if !p.eat_if(b']') {
        loop {
            p.eat(b'[')?;
            let mut v = [0.0; 4];
            for (i, x) in v.iter_mut().enumerate() {
                if i > 0 {
                    p.eat(b',')?;
                }
                *x = p.number()?;
            }
            p.eat(b']')?;
            rects.push(Rect::new(v[0], v[1], v[2], v[3]));
            if p.eat_if(b']') {
                break;
            }
            p.eat(b',')?;
        }
    }
    let mut props = None;
    if p.eat_if(b',') {
        p.eat_str("\"props\"")?;
        p.eat(b':')?;
        p.eat(b'[')?;
        let mut ids = vec![];
        if !p.eat_if(b']') {
            loop {
                ids.push(p.string()?);
                if p.eat_if(b']') {
                    break;
                }
                p.eat(b',')?;
            }
        }
        props = Some(ids);
    }
    p.eat(b'}')?;
    p.skip_space();
    p.s.is_empty().then_some(Sidecar {
        text_rects: rects,
        props,
    })
}

#[cfg(test)]
fn parse_text_rects(text: &str) -> Option<Vec<Rect>> {
    parse_sidecar(text).map(|s| s.text_rects)
}

struct Parser<'a> {
    s: &'a [u8],
}

impl Parser<'_> {
    fn skip_space(&mut self) {
        while let [b' ' | b'\n' | b'\r' | b'\t', rest @ ..] = self.s {
            self.s = rest;
        }
    }

    fn eat_if(&mut self, c: u8) -> bool {
        self.skip_space();
        match self.s.split_first() {
            Some((&first, rest)) if first == c => {
                self.s = rest;
                true
            }
            _ => false,
        }
    }

    fn eat(&mut self, c: u8) -> Option<()> {
        self.eat_if(c).then_some(())
    }

    fn eat_str(&mut self, word: &str) -> Option<()> {
        self.skip_space();
        self.s = self.s.strip_prefix(word.as_bytes())?;
        Some(())
    }

    /// A string without escapes.
    fn string(&mut self) -> Option<String> {
        self.eat(b'"')?;
        let end = self.s.iter().position(|b| *b == b'"')?;
        let (body, rest) = self.s.split_at(end);
        if body.contains(&b'\\') {
            return None;
        }
        let out = std::str::from_utf8(body).ok()?.to_string();
        self.s = &rest[1..];
        Some(out)
    }

    fn number(&mut self) -> Option<f64> {
        self.skip_space();
        let end = self
            .s
            .iter()
            .position(|b| !matches!(b, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'))
            .unwrap_or(self.s.len());
        let (n, rest) = self.s.split_at(end);
        let v: f64 = std::str::from_utf8(n).ok()?.parse().ok()?;
        self.s = rest;
        v.is_finite().then_some(v)
    }
}

/// The line printed for a frame: `PASS`/`FAIL`, the name, the numbers or what went wrong.
pub fn describe(f: &FrameReport) -> String {
    match &f.outcome {
        Outcome::Compared(r) => {
            let verdict = if r.passes { "PASS" } else { "FAIL" };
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
            if let Some(props) = f.props.as_ref().filter(|p| !p.is_empty()) {
                let _ = write!(line, "  props: {}", props.join(","));
            }
            if let Some(sheet) = &f.sheet {
                let _ = write!(line, "  -> {}", sheet.display());
            }
            line
        }
        Outcome::NoRustFrame => format!("FAIL {}  no Rust frame", f.name),
        Outcome::NoSwiftFrame => format!("FAIL {}  no Swift frame", f.name),
        Outcome::Sizes { swift, rust } => format!(
            "FAIL {}  sizes differ: Swift {}×{}, Rust {}×{}",
            f.name, swift.0, swift.1, rust.0, rust.1
        ),
        Outcome::NoTextRects(e) => format!("FAIL {}  no text rects: {e}", f.name),
        Outcome::Unreadable(e) => format!("FAIL {}  unreadable: {e}", f.name),
    }
}

/// `compare <swift_dir> <rust_dir> [--diff <dir>]` (`args` after `compare`). Returns the exit
/// code: 0 when every frame passes, 1 when any fails, 2 on bad arguments or nothing to compare.
pub fn run(args: &[String]) -> i32 {
    let mut dirs = vec![];
    let mut diff = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--diff" {
            diff = args.get(i + 1).map(PathBuf::from);
            i += 2;
        } else {
            dirs.push(PathBuf::from(&args[i]));
            i += 1;
        }
    }
    let [swift, rust] = &dirs[..] else {
        eprintln!("usage: catav-snap compare <swift_dir> <rust_dir> [--diff <dir>]");
        return 2;
    };
    let diff = diff.unwrap_or_else(|| rust.join("diff"));
    let report = match compare_dirs(swift, rust, &diff) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("catav-snap compare: {e}");
            return 2;
        }
    };
    for f in &report {
        println!("{}", describe(f));
    }
    for line in summary(&rust.display().to_string(), &report) {
        println!("{line}");
    }
    let failed = report.iter().filter(|f| !f.outcome.passes()).count();
    if failed == 0 { 0 } else { 1 }
}

/// The closing lines: every frame, then the frames without props and those with props (or
/// whose sidecar doesn't say), each as `N frames, P pass, F fail`.
pub fn summary(dir: &str, report: &[FrameReport]) -> Vec<String> {
    let count = |frames: &[&FrameReport]| {
        let failed = frames.iter().filter(|f| !f.outcome.passes()).count();
        format!(
            "{} frames, {} pass, {failed} fail",
            frames.len(),
            frames.len() - failed
        )
    };
    let all: Vec<&FrameReport> = report.iter().collect();
    let (free, rest): (Vec<&FrameReport>, Vec<&FrameReport>) =
        report.iter().partition(|f| f.prop_free());
    vec![
        format!("{dir}: {}", count(&all)),
        format!("{dir}: prop-free: {}", count(&free)),
        format!("{dir}: with props: {}", count(&rest)),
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
    fn sidecars_carry_the_props() {
        let dir = std::env::temp_dir().join(format!("catav-snap-props-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a-01.text.json");
        for props in [
            None,
            Some(vec![]),
            Some(vec!["santaHat".to_string(), "garland".into()]),
        ] {
            let sidecar = Sidecar {
                text_rects: vec![Rect::new(1.0, 2.0, 3.0, 4.0)],
                props,
            };
            write_sidecar(&path, &sidecar).unwrap();
            assert_eq!(read_sidecar(&path).unwrap(), sidecar);
        }
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            parse_sidecar("{\"text_rects\": [], \"props\": [\"a\",\"b\"]}").map(|s| s.props),
            Some(Some(vec!["a".to_string(), "b".to_string()]))
        );
        for bad in [
            "{\"text_rects\": [], \"props\": [\"a\",]}",
            "{\"text_rects\": [], \"props\": [a]}",
            "{\"text_rects\": [], \"prop\": []}",
            "{\"text_rects\": [], \"props\": [\"a\\\"\"]}",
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
        };
        let report = [
            frame("a-01", &pass, Some(vec![])),
            frame("a-02", &Outcome::NoRustFrame, None),
            frame("a-03", &Outcome::NoSwiftFrame, Some(vec![])),
            frame("b-01", &pass, Some(vec!["teaMug".into()])),
        ];
        assert_eq!(
            summary("d", &report),
            vec![
                "d: 4 frames, 2 pass, 2 fail",
                "d: prop-free: 2 frames, 1 pass, 1 fail",
                "d: with props: 2 frames, 1 pass, 1 fail",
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
