//! The desktop's faces (Windows and Linux): the system's UI font family, when one loads, over
//! the bundled Noto Sans and Noto Sans JP, which fill in the characters it lacks.
//!
//! - **Weights:** the run's `NSFont.Weight` as a weight class (regular 400, medium 500,
//!   semibold 600, bold 700, …), through the face's `wght` axis if it has one, else from the
//!   family's static face nearest it. There is no rounded UI font off the Mac, so
//!   `FontKind::Rounded` is the same face a step heavier.
//! - **Optical size:** a face with an `opsz` axis (Segoe UI Variable) is set to the run's size,
//!   held to the axis.

use super::bundled;
use super::{FaceFonts, FaceSource, interpolate};
use crate::display_list::{FontKind, TextRun};
use memmap2::Mmap;
use std::fs::File;
use std::ops::Deref;
use std::path::Path;
use ttf_parser::{Face, Tag};

const WGHT: Tag = Tag::from_bytes(b"wght");
const OPSZ: Tag = Tag::from_bytes(b"opsz");

/// `NSFont.Weight` → weight class (the `wght` axis' scale and OS/2's): ultraLight, thin,
/// light, regular, medium, semibold, bold, heavy, black.
const WEIGHT_CLASS: [(f32, f32); 9] = [
    (-0.8, 100.0),
    (-0.6, 200.0),
    (-0.4, 300.0),
    (0.0, 400.0),
    (0.23, 500.0),
    (0.3, 600.0),
    (0.4, 700.0),
    (0.56, 800.0),
    (0.62, 900.0),
];

/// How much heavier `FontKind::Rounded` draws than `System`: one weight class.
const ROUNDED_STEP: f32 = 100.0;

/// The weight class `font` draws at for `weight` (an `NSFont.Weight`): the table, linear in
/// between, held at the ends; a step heavier for `Rounded`.
fn weight_class(font: FontKind, weight: f32) -> f32 {
    let class = interpolate(&WEIGHT_CLASS, weight);
    match font {
        FontKind::System => class,
        FontKind::Rounded => class + ROUNDED_STEP,
    }
}

/// The desktop's text: the system's UI font over the bundled fonts, or those alone.
pub type DesktopFonts = FaceFonts<DesktopFaces>;

/// The families a desktop run draws from, in order: the system's UI font (when one loaded),
/// then the bundled Noto Sans and Noto Sans JP.
pub struct DesktopFaces {
    families: Vec<Family>,
}

impl DesktopFaces {
    /// `system`, if any, over the bundled families.
    pub(super) fn new(system: Option<Family>) -> DesktopFaces {
        DesktopFaces {
            families: system.into_iter().chain(bundled::families()).collect(),
        }
    }

    /// The system's UI face the text draws with, as its file's bytes (mapped, and parsed when
    /// it loaded) and the face's index in it: the variable face, or the regular one of static
    /// faces. `None` when the bundled fonts draw alone.
    pub fn system_face(&self) -> Option<(&[u8], u32)> {
        self.families.first()?.regular()
    }
}

impl FaceSource for DesktopFaces {
    fn face(&self, run: &TextRun) -> Option<Face<'_>> {
        self.families.first()?.face(run)
    }

    fn fallbacks(&self, run: &TextRun) -> Vec<Face<'_>> {
        self.families
            .iter()
            .skip(1)
            .filter_map(|f| f.face(run))
            .collect()
    }
}

/// A font file's bytes: mapped read-only from disk, or built into the binary.
pub(super) enum Bytes {
    Mapped(Mmap),
    Bundled(&'static [u8]),
}

impl Deref for Bytes {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Mapped(m) => m,
            Bytes::Bundled(b) => b,
        }
    }
}

/// The installed font at `path` mapped read-only (as `MacFonts` maps SF: clean, file-backed
/// pages, out of the app's footprint), or `None` if it can't be opened or mapped.
pub(super) fn map_file(path: &Path) -> Option<Bytes> {
    let file = File::open(path).ok()?;
    // SAFETY: a mapping is undefined behavior if its file changes while mapped. These are the
    // system's installed fonts (the Windows Fonts folder, fontconfig's font folders), which only
    // installers change, and they replace a file rather than rewrite it: on Linux a package
    // update renames a new file over the old one, whose mapped pages stay intact; on Windows the
    // Fonts folder takes administrator rights. A rewrite in place while the cat runs is the risk
    // every program that maps fonts takes (fontconfig's and DirectWrite's own caches map them).
    unsafe { Mmap::map(&file) }.ok().map(Bytes::Mapped)
}

/// One face of a family: its file (and the face's index in a collection), its weight class,
/// and whether it varies through a `wght` axis.
pub(super) struct FaceFile {
    bytes: Bytes,
    index: u32,
    weight: f32,
    variable: bool,
}

impl FaceFile {
    /// The face at `index` in `bytes`, or `None` if it doesn't parse.
    pub(super) fn new(bytes: Bytes, index: u32) -> Option<FaceFile> {
        let face = Face::parse(&bytes, index).ok()?;
        let variable = face.variation_axes().into_iter().any(|a| a.tag == WGHT);
        let weight = face.weight().to_number() as f32;
        Some(FaceFile {
            bytes,
            index,
            weight,
            variable,
        })
    }

    pub(super) fn weight(&self) -> f32 {
        self.weight
    }

    pub(super) fn is_variable(&self) -> bool {
        self.variable
    }

    /// The face's bytes and index, if they were mapped from a file (`None` for a bundled face).
    fn mapped(&self) -> Option<(&[u8], u32)> {
        match &self.bytes {
            Bytes::Mapped(m) => Some((m, self.index)),
            Bytes::Bundled(_) => None,
        }
    }
}

/// A family's faces: one variable face, or static faces at their weights (Segoe UI's regular,
/// semibold and bold).
pub(super) struct Family(Vec<FaceFile>);

impl Family {
    /// The family of `faces`, `None` if there are none.
    pub(super) fn new(faces: Vec<FaceFile>) -> Option<Family> {
        (!faces.is_empty()).then_some(Family(faces))
    }

    /// The face text draws with at the regular weight (the variable face, else the static face
    /// nearest 400), if it was mapped from a file.
    fn regular(&self) -> Option<(&[u8], u32)> {
        let face = match self.0.iter().find(|f| f.variable) {
            Some(f) => f,
            None => &self.0[nearest(self.0.iter().map(|f| f.weight), 400.0)?],
        };
        face.mapped()
    }

    /// The face for `run`: a variable face at the run's weight class, else the static face
    /// nearest it; and at the run's size if the face has an `opsz` axis.
    fn face(&self, run: &TextRun) -> Option<Face<'_>> {
        let class = weight_class(run.font, run.weight);
        let file = match self.0.iter().find(|f| f.variable) {
            Some(f) => f,
            None => &self.0[nearest(self.0.iter().map(|f| f.weight), class)?],
        };
        let mut face = Face::parse(&file.bytes, file.index).ok()?;
        // Each is a no-op on a face without the axis; ttf-parser holds the value to the axis.
        face.set_variation(WGHT, class);
        face.set_variation(OPSZ, run.size);
        Some(face)
    }
}

/// The index of the weight nearest `target`, the heavier of two as near (small text reads
/// better bolder); `None` for none.
fn nearest(weights: impl Iterator<Item = f32>, target: f32) -> Option<usize> {
    let mut best: Option<(usize, f32, f32)> = None; // (index, distance, weight)
    for (i, w) in weights.enumerate() {
        let d = (w - target).abs();
        let closer = match best {
            None => true,
            Some((_, bd, bw)) => d < bd || (d == bd && w > bw),
        };
        if closer {
            best = Some((i, d, w));
        }
    }
    best.map(|(i, ..)| i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_map_to_classes_and_rounded_is_a_step_heavier() {
        assert_eq!(weight_class(FontKind::System, 0.0), 400.0);
        assert_eq!(weight_class(FontKind::System, 0.23), 500.0);
        assert_eq!(weight_class(FontKind::System, 0.3), 600.0);
        assert_eq!(weight_class(FontKind::System, 0.4), 700.0);
        assert_eq!(weight_class(FontKind::Rounded, 0.3), 700.0);
        assert_eq!(weight_class(FontKind::Rounded, 0.4), 800.0);
        assert_eq!(weight_class(FontKind::System, 0.35), 650.0);
        assert_eq!(weight_class(FontKind::System, -2.0), 100.0);
        assert_eq!(weight_class(FontKind::System, 2.0), 900.0);
        assert_eq!(weight_class(FontKind::System, f32::NAN), 100.0);
    }

    #[test]
    fn the_nearest_static_face_wins_and_ties_go_heavier() {
        let segoe = [400.0, 600.0, 700.0];
        let pick = |target| nearest(segoe.into_iter(), target);
        assert_eq!(pick(400.0), Some(0));
        assert_eq!(pick(500.0), Some(1)); // medium: between regular and semibold
        assert_eq!(pick(600.0), Some(1));
        assert_eq!(pick(800.0), Some(2));
        assert_eq!(pick(100.0), Some(0));
        assert_eq!(nearest([400.0, 700.0].into_iter(), 550.0), Some(1));
        assert_eq!(nearest(std::iter::empty(), 400.0), None);
    }
}
