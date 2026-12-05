//! Text from font files, laid out as CoreText lays out a `CATextLayer`'s line: a shaper
//! ([`FaceFonts`]) over a source of faces ([`FaceSource`]).
//!
//! On the Mac ([`MacFonts`]): SF (`SFNS.ttf`) for `NSFont.systemFont` and SF Rounded
//! (`SFNSRounded.ttf`) for `CatRenderer.roundedFont`, with Lucida Grande for the glyphs SF lacks
//! (⇥), as CoreText falls back. On Windows and Linux ([`DesktopFonts`]): the system's UI font
//! ([`WindowsFonts`], [`LinuxFonts`]) over the bundled Noto Sans subset ([`BundledFonts`]),
//! which draws alone when no system font loads.
//!
//! Checked against CoreText in `tests/text.rs` (`tests/data/cg/text_metrics.txt`):
//! - **Variations:** `wght` from the `NSFont.Weight` through CoreText's own table per font
//!   (semibold is 590 in SF, 590.8 in SF Rounded), and SF's `opsz` at the point size, held to
//!   17 … 96. Other axes stay at their defaults.
//! - **Advances:** each glyph's width at those coordinates, plus the `trak` table's tracking at
//!   the point size (SF adds 82/2048 em at 6 pt and below), plus GPOS pair kerning (the `kern`
//!   feature) with the next glyph. One glyph per character: no ligatures or other substitutions.
//! - **Line:** the width is the sum of the advances; ascent and descent are the font's.

mod bundled;
mod desktop;
mod linux;
mod windows;

pub use crate::raster::Fonts;
pub use bundled::BundledFonts;
/// The bundled faces' bytes, for the desktop's windows' text (egui), which the cat's share.
pub use bundled::{JIS as BUNDLED_JIS, LATIN as BUNDLED_LATIN};
pub use desktop::{DesktopFaces, DesktopFonts};
pub use linux::LinuxFonts;
pub use windows::WindowsFonts;

use crate::display_list::{FontKind, TextRun};
use crate::raster::text;
use catav_core::math;
use memmap2::Mmap;
use std::fs::File;
use tiny_skia::{Path, PathBuilder, Transform};
use ttf_parser::gpos::{Device, PairAdjustment, PositioningSubtable, ValueRecord};
use ttf_parser::{Face, GlyphId, Tag};

const SYSTEM: &str = "/System/Library/Fonts/SFNS.ttf";
const ROUNDED: &str = "/System/Library/Fonts/SFNSRounded.ttf";
const FALLBACK: &str = "/System/Library/Fonts/LucidaGrande.ttc";
/// `.LucidaGrandeUI` and `.LucidaGrandeUI-Bold` in `LucidaGrande.ttc`.
const FALLBACK_REGULAR: u32 = 2;
const FALLBACK_BOLD: u32 = 3;

/// `NSFont.Weight` → `wght`, as CoreText maps it for SF and for SF Rounded (dumped from
/// `CTFontCopyVariation`): ultraLight, thin, light, regular, medium, semibold, bold, heavy, black.
const SYSTEM_WGHT: [(f32, f32); 9] = [
    (-0.8, 30.925),
    (-0.6, 110.725),
    (-0.4, 274.315),
    (0.0, 400.0),
    (0.23, 510.0),
    (0.3, 590.0),
    (0.4, 700.0),
    (0.56, 860.0),
    (0.62, 1000.0),
];
const ROUNDED_WGHT: [(f32, f32); 9] = [
    (-0.8, 28.9299),
    (-0.6, 112.72),
    (-0.4, 276.3099),
    (0.0, 400.0),
    (0.23, 508.0),
    (0.3, 590.8),
    (0.4, 700.0),
    (0.56, 858.3999),
    (0.62, 1000.0),
];

/// The `wght` CoreText gives `font` at `weight` (an `NSFont.Weight`): its table, linear in
/// between, held at the ends.
pub fn wght_for(font: FontKind, weight: f32) -> f32 {
    let table = match font {
        FontKind::System => &SYSTEM_WGHT,
        FontKind::Rounded => &ROUNDED_WGHT,
    };
    interpolate(table, weight)
}

/// `table`'s value at `weight`: linear between its rows, held at the ends (and at the first row
/// for NaN).
fn interpolate(table: &[(f32, f32)], weight: f32) -> f32 {
    let (first, last) = (table[0], table[table.len() - 1]);
    if weight.is_nan() || weight <= first.0 {
        return first.1;
    }
    if weight >= last.0 {
        return last.1;
    }
    for pair in table.windows(2) {
        let ((w0, v0), (w1, v1)) = (pair[0], pair[1]);
        if weight <= w1 {
            return v0 + (v1 - v0) * (weight - w0) / (w1 - w0);
        }
    }
    last.1
}

/// SF's optical size at `size` points: the size, held to the axis' 17 … 96.
pub fn opsz_for(size: f32) -> f32 {
    math::min(math::max(size as f64, 17.0), 96.0) as f32
}

/// A laid-out glyph.
#[derive(Clone, Debug, PartialEq)]
pub struct Glyph {
    pub id: u16,
    /// From a fallback face rather than the run's own.
    pub fallback: bool,
    /// The pen's position on the line, in canvas units.
    pub x: f32,
    /// Width, tracking and kerning with the next glyph, in canvas units.
    pub advance: f32,
}

/// A run laid out on one line, in canvas units.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub glyphs: Vec<Glyph>,
    pub width: f32,
    pub ascent: f32,
    pub descent: f32,
}

/// Where a [`FaceFonts`] finds its faces: the run's own, and the ones that fill in the
/// characters it lacks.
pub trait FaceSource {
    /// The face that draws `run`: its font at its weight and size, the variations set. `None`
    /// draws nothing.
    fn face(&self, run: &TextRun) -> Option<Face<'_>>;

    /// The faces to try, in order, for a character the run's own face lacks, set up for `run`.
    /// Asked only when one is missing.
    fn fallbacks(&self, run: &TextRun) -> Vec<Face<'_>>;
}

/// Lays text out on one line from a [`FaceSource`]'s faces: one glyph per character from the
/// run's face or else the first fallback that has it (`.notdef` from the run's face when none
/// does); the run's face's `trak` tracking and GPOS kerning between two of its own glyphs; the
/// line's ascent and descent from the run's face.
pub struct FaceFonts<S> {
    source: S,
}

impl<S: FaceSource> FaceFonts<S> {
    pub fn new(source: S) -> FaceFonts<S> {
        FaceFonts { source }
    }

    /// Where the faces come from.
    pub fn source(&self) -> &S {
        &self.source
    }

    /// Lays `run` out on one line.
    pub fn line(&self, run: &TextRun) -> Line {
        self.shape(run, false).0
    }

    /// The line, and with `outlines` each glyph's outline in line space (pen at the origin,
    /// baseline y = 0, y up, canvas units).
    fn shape(&self, run: &TextRun, outlines: bool) -> (Line, Vec<Path>) {
        let empty = Line {
            glyphs: Vec::new(),
            width: 0.0,
            ascent: 0.0,
            descent: 0.0,
        };
        let Some(face) = self.source.face(run) else {
            return (empty, Vec::new());
        };
        let size = run.size;
        let scale = |f: &Face| size / f.units_per_em() as f32;
        let tracking = tracking(&face, size);
        let kerning = Kerning::new(&face);
        let mut fallbacks: Option<Vec<Face>> = None;
        // (glyph, the fallback it's from: None for the run's own face)
        let ids: Vec<(GlyphId, Option<usize>)> = run
            .text
            .chars()
            .map(|c| match face.glyph_index(c) {
                Some(g) => (g, None),
                None => fallbacks
                    .get_or_insert_with(|| self.source.fallbacks(run))
                    .iter()
                    .enumerate()
                    .find_map(|(i, f)| f.glyph_index(c).map(|g| (g, Some(i))))
                    .unwrap_or((GlyphId(0), None)),
            })
            .collect();
        let fallbacks = fallbacks.unwrap_or_default();
        let mut glyphs = Vec::with_capacity(ids.len());
        let mut paths = Vec::new();
        let mut x = 0.0;
        for (i, &(id, from)) in ids.iter().enumerate() {
            let f = match from {
                Some(k) => &fallbacks[k],
                None => &face,
            };
            let mut units = f.glyph_hor_advance(id).unwrap_or(0) as f32;
            if from.is_none() {
                units += tracking;
                if let Some(&(next, None)) = ids.get(i + 1) {
                    units += kerning.pair(&face, id, next);
                }
            }
            let advance = units * scale(f);
            if outlines {
                let mut outline =
                    Outline::new(Transform::from_row(scale(f), 0.0, 0.0, scale(f), x, 0.0));
                f.outline_glyph(id, &mut outline);
                paths.extend(outline.path.finish());
            }
            glyphs.push(Glyph {
                id: id.0,
                fallback: from.is_some(),
                x,
                advance,
            });
            x += advance;
        }
        let line = Line {
            glyphs,
            width: x,
            ascent: face.ascender() as f32 * scale(&face),
            descent: -(face.descender() as f32) * scale(&face),
        };
        (line, paths)
    }
}

impl<S: FaceSource> Fonts for FaceFonts<S> {
    fn glyph_paths(&self, run: &TextRun) -> Vec<Path> {
        let (line, paths) = self.shape(run, true);
        let ts = text::line_transform(run, line.width, line.ascent);
        paths.into_iter().filter_map(|p| p.transform(ts)).collect()
    }

    fn line_width(&self, run: &TextRun) -> f32 {
        self.line(run).width
    }
}

/// The Mac's text: SF and SF Rounded, Lucida Grande for what SF lacks.
pub type MacFonts = FaceFonts<MacFaces>;

/// SF, SF Rounded and Lucida Grande from `/System/Library/Fonts`, mapped read-only: their pages
/// are the files' own, clean and read in on demand, so they stay out of the app's physical
/// footprint (read onto the heap they cost 12.8 MB).
pub struct MacFaces {
    system: Mmap,
    rounded: Mmap,
    fallback: Option<Mmap>,
}

/// The file at `path` mapped read-only, or `None` if it can't be opened or mapped.
fn map(path: &str) -> Option<Mmap> {
    let file = File::open(path).ok()?;
    // SAFETY: a mapping is undefined behavior if its file changes while mapped. These are macOS's
    // own fonts on the sealed, read-only system volume, which nothing writes while it is mounted.
    unsafe { Mmap::map(&file) }.ok()
}

impl MacFonts {
    /// The fonts, or `None` if SF or SF Rounded can't be read or parsed.
    pub fn load() -> Option<MacFonts> {
        let faces = MacFaces {
            system: map(SYSTEM)?,
            rounded: map(ROUNDED)?,
            fallback: map(FALLBACK),
        };
        Face::parse(&faces.system, 0).ok()?;
        Face::parse(&faces.rounded, 0).ok()?;
        Some(FaceFonts::new(faces))
    }
}

impl FaceSource for MacFaces {
    /// The run's own face at its weight and size.
    fn face(&self, run: &TextRun) -> Option<Face<'_>> {
        let data = match run.font {
            FontKind::System => &self.system,
            FontKind::Rounded => &self.rounded,
        };
        let mut face = Face::parse(data, 0).ok()?;
        face.set_variation(Tag::from_bytes(b"wght"), wght_for(run.font, run.weight));
        if run.font == FontKind::System {
            face.set_variation(Tag::from_bytes(b"opsz"), opsz_for(run.size));
        }
        Some(face)
    }

    /// Lucida Grande, bold from medium up (as CoreText picks it).
    fn fallbacks(&self, run: &TextRun) -> Vec<Face<'_>> {
        let index = if run.weight >= 0.23 {
            FALLBACK_BOLD
        } else {
            FALLBACK_REGULAR
        };
        self.fallback
            .as_ref()
            .and_then(|data| Face::parse(data, index).ok())
            .into_iter()
            .collect()
    }
}

/// Draws no text: the fallback when the Mac's fonts can't be read ([`MacFonts::load`] is
/// `None`), and for drawings without any.
pub struct NoText;

impl Fonts for NoText {
    fn glyph_paths(&self, _run: &TextRun) -> Vec<Path> {
        Vec::new()
    }

    fn line_width(&self, _run: &TextRun) -> f32 {
        0.0
    }
}

/// The `trak` table's normal track at `size` points, in font units: linear between its sizes,
/// held at the ends. 0 without one.
fn tracking(face: &Face, size: f32) -> f32 {
    let Some(trak) = face.tables().trak else {
        return 0.0;
    };
    let sizes: Vec<f32> = trak.horizontal.sizes.into_iter().map(|s| s.0).collect();
    let Some(track) = trak.horizontal.tracks.into_iter().find(|t| t.value == 0.0) else {
        return 0.0;
    };
    let values: Vec<f32> = track.values.into_iter().map(f32::from).collect();
    if sizes.is_empty() || sizes.len() != values.len() {
        return 0.0;
    }
    if size <= sizes[0] {
        return values[0];
    }
    for i in 1..sizes.len() {
        if size <= sizes[i] {
            let t = (size - sizes[i - 1]) / (sizes[i] - sizes[i - 1]);
            return values[i - 1] + (values[i] - values[i - 1]) * t;
        }
    }
    values[values.len() - 1]
}

/// GPOS pair kerning: the `kern` feature's lookups for Latin (or the default script).
struct Kerning {
    lookups: Vec<u16>,
}

impl Kerning {
    fn new(face: &Face) -> Kerning {
        let mut lookups = Vec::new();
        if let Some(gpos) = face.tables().gpos {
            let script = gpos
                .scripts
                .find(Tag::from_bytes(b"latn"))
                .or_else(|| gpos.scripts.find(Tag::from_bytes(b"DFLT")));
            if let Some(lang) = script.and_then(|s| s.default_language) {
                for fi in lang.feature_indices {
                    if let Some(f) = gpos.features.get(fi)
                        && f.tag == Tag::from_bytes(b"kern")
                    {
                        lookups.extend(f.lookup_indices);
                    }
                }
            }
        }
        lookups.sort_unstable();
        lookups.dedup();
        Kerning { lookups }
    }

    /// The x advance adjustment of `left` before `right`, in font units, at the face's
    /// variation coordinates.
    fn pair(&self, face: &Face, left: GlyphId, right: GlyphId) -> f32 {
        let Some(gpos) = face.tables().gpos else {
            return 0.0;
        };
        let mut total = 0.0;
        for &li in &self.lookups {
            let Some(lookup) = gpos.lookups.get(li) else {
                continue;
            };
            for si in 0..lookup.subtables.len() {
                let Some(PositioningSubtable::Pair(pair)) =
                    lookup.subtables.get::<PositioningSubtable>(si)
                else {
                    continue;
                };
                let found = match pair {
                    PairAdjustment::Format1 { coverage, sets } => coverage
                        .get(left)
                        .and_then(|i| sets.get(i))
                        .and_then(|set| set.get(right)),
                    PairAdjustment::Format2 {
                        coverage,
                        classes,
                        matrix,
                    } => coverage
                        .get(left)
                        .and_then(|_| matrix.get((classes.0.get(left), classes.1.get(right)))),
                };
                if let Some((first, _)) = found {
                    total += x_advance(face, &first);
                    break;
                }
            }
        }
        total
    }
}

/// A value record's x advance, with its variation delta.
fn x_advance(face: &Face, v: &ValueRecord) -> f32 {
    let delta = match v.x_advance_device {
        Some(Device::Variation(d)) => face
            .tables()
            .gdef
            .and_then(|g| {
                g.glyph_variation_delta(d.outer_index, d.inner_index, face.variation_coordinates())
            })
            .unwrap_or(0.0),
        _ => 0.0,
    };
    v.x_advance as f32 + delta
}

/// A glyph's outline as a tiny-skia path, through `ts` (font units to line space).
struct Outline {
    ts: Transform,
    path: PathBuilder,
}

impl Outline {
    fn new(ts: Transform) -> Outline {
        Outline {
            ts,
            path: PathBuilder::new(),
        }
    }

    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        let mut p = [tiny_skia::Point::from_xy(x, y)];
        self.ts.map_points(&mut p);
        (p[0].x, p[0].y)
    }
}

impl ttf_parser::OutlineBuilder for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.map(x, y);
        self.path.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.map(x, y);
        self.path.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (x1, y1) = self.map(x1, y1);
        let (x, y) = self.map(x, y);
        self.path.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (x1, y1) = self.map(x1, y1);
        let (x2, y2) = self.map(x2, y2);
        let (x, y) = self.map(x, y);
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.path.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wght_is_linear_between_core_texts_weights_and_held_at_the_ends() {
        assert_eq!(wght_for(FontKind::System, 0.3), 590.0);
        assert_eq!(wght_for(FontKind::Rounded, 0.3), 590.8);
        assert!((wght_for(FontKind::System, 0.35) - 645.0).abs() < 1e-3);
        assert_eq!(wght_for(FontKind::System, -2.0), 30.925);
        assert_eq!(wght_for(FontKind::System, 2.0), 1000.0);
        assert_eq!(wght_for(FontKind::System, f32::NAN), 30.925);
    }

    #[test]
    fn opsz_follows_the_size_within_the_axis() {
        assert_eq!(opsz_for(4.6), 17.0);
        assert_eq!(opsz_for(20.0), 20.0);
        assert_eq!(opsz_for(200.0), 96.0);
    }
}
