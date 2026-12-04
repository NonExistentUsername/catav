//! Segoe UI from the Windows Fonts folder, mapped read-only: Segoe UI Variable
//! (`SegUIVar.ttf`, Windows 11, with `wght` and `opsz` axes like SF) if it is there, else the
//! static Segoe UI faces (`segoeui.ttf`, `seguisb.ttf` semibold, `segoeuib.ttf` bold).

use super::FaceFonts;
use super::desktop::{DesktopFaces, DesktopFonts, FaceFile, Family, map_file};
use std::path::Path;

const VARIABLE: &str = "SegUIVar.ttf";
const STATIC: [&str; 3] = ["segoeui.ttf", "seguisb.ttf", "segoeuib.ttf"];

/// Segoe UI over the bundled fonts.
pub struct WindowsFonts;

impl WindowsFonts {
    /// Segoe UI from `%WINDIR%\Fonts`; `None` without `WINDIR` (off Windows) or a Segoe UI face
    /// there that parses.
    pub fn load() -> Option<DesktopFonts> {
        let windir = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot"))?;
        WindowsFonts::load_from(&Path::new(&windir).join("Fonts"))
    }

    /// Segoe UI from the Fonts folder `dir`.
    pub fn load_from(dir: &Path) -> Option<DesktopFonts> {
        let face = |name: &str| map_file(&dir.join(name)).and_then(|b| FaceFile::new(b, 0));
        let faces = match face(VARIABLE) {
            Some(f) if f.is_variable() => vec![f],
            _ => STATIC.into_iter().filter_map(face).collect(),
        };
        let family = Family::new(faces)?;
        Some(FaceFonts::new(DesktopFaces::new(Some(family))))
    }
}
