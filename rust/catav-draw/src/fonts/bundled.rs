//! The fonts the desktop app carries in its binary (`assets/fonts/`, rebuilt by
//! `scripts/subset-fonts.sh`, SIL Open Font License 1.1 in `assets/fonts/OFL.txt`):
//!
//! - **Noto Sans**, variable (weights 400 to 900): Latin, Latin-1, Latin Extended-A, Cyrillic
//!   with Ukrainian Ґ, punctuation, € ₴ №. 95 KB.
//! - **Noto Sans JP**, variable: the JIS keys' 英数 かな カナ, and the PC keycaps' arrows
//!   ← ↑ → ↓, which Noto Sans lacks. 5 KB.
//!
//! They fill in, glyph by glyph, what the system's UI font lacks, and draw alone when there is
//! none.

use super::FaceFonts;
use super::desktop::{Bytes, DesktopFaces, DesktopFonts, FaceFile, Family};

/// Noto Sans (the subset), as the binary carries it.
pub const LATIN: &[u8] = include_bytes!("../../assets/fonts/NotoSans-Subset.ttf");
/// Noto Sans JP (the JIS keycaps and the arrows), as the binary carries it.
pub const JIS: &[u8] = include_bytes!("../../assets/fonts/NotoSansJP-JIS.ttf");

/// The bundled fonts on their own: what the desktop draws with when it finds no system font.
/// Always available.
pub struct BundledFonts;

impl BundledFonts {
    pub fn load() -> DesktopFonts {
        FaceFonts::new(DesktopFaces::new(None))
    }
}

/// Noto Sans, then Noto Sans JP: the fallbacks under every desktop face.
pub(super) fn families() -> Vec<Family> {
    [LATIN, JIS]
        .into_iter()
        .filter_map(|data| FaceFile::new(Bytes::Bundled(data), 0))
        .filter_map(|face| Family::new(vec![face]))
        .collect()
}
