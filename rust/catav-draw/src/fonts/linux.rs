//! The desktop's UI font as fontconfig names it: the file `fc-match` gives for `system-ui`
//! (GNOME's Adwaita Sans or Cantarell, KDE's Noto Sans, …), else for `sans-serif`, run through
//! `std::process` (no fontconfig crate or C library), mapped read-only. A static face also
//! brings the semibold and bold faces fontconfig matches, if they are the same family's.

use super::FaceFonts;
use super::desktop::{DesktopFaces, DesktopFonts, FaceFile, Family, map_file};
use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Stdio};

/// What `fc-match` prints for its match, a line each: the file; the index (the face in a
/// collection, and above bit 16 a variable font's named instance); the first family name.
const FORMAT: &str = "%{file}\\n%{index}\\n%{family[0]}";

/// fontconfig's UI font over the bundled fonts.
pub struct LinuxFonts;

impl LinuxFonts {
    /// fontconfig's UI font; `None` without `fc-match` (a bare container) or a face it names
    /// that parses.
    pub fn load() -> Option<DesktopFonts> {
        load_with(OsStr::new("fc-match"))
    }
}

/// [`LinuxFonts::load`] through the program `fc_match`.
fn load_with(fc_match: &OsStr) -> Option<DesktopFonts> {
    let family = ["system-ui", "sans-serif"]
        .into_iter()
        .find_map(|pattern| family(fc_match, pattern))?;
    Some(FaceFonts::new(DesktopFaces::new(Some(family))))
}

/// The family fontconfig matches `pattern` to: the face it picks and, for a static face, the
/// family's semibold and bold faces.
fn family(fc_match: &OsStr, pattern: &str) -> Option<Family> {
    let (regular, name) = matched(fc_match, pattern)?;
    let mut faces = vec![regular];
    if !faces[0].is_variable() {
        for style in ["semibold", "bold"] {
            if let Some((face, n)) = matched(fc_match, &format!("{pattern}:{style}"))
                && n == name
                && !face.is_variable()
                && faces.iter().all(|f| f.weight() != face.weight())
            {
                faces.push(face);
            }
        }
    }
    Family::new(faces)
}

/// The face `fc-match` picks for `pattern`, and its family name; `None` if it doesn't run,
/// matches nothing, or names a file that isn't a face ttf-parser reads (a bitmap font).
fn matched(fc_match: &OsStr, pattern: &str) -> Option<(FaceFile, String)> {
    let out = Command::new(fc_match)
        .args(["-f", FORMAT, pattern])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let out = String::from_utf8(out.stdout).ok()?;
    let (file, index, family) = parse(&out)?;
    let face = FaceFile::new(map_file(Path::new(file))?, index)?;
    Some((face, family.to_string()))
}

/// `fc-match`'s output in [`FORMAT`]: the file, the face's index (without a named instance),
/// the family.
fn parse(out: &str) -> Option<(&str, u32, &str)> {
    let mut lines = out.split('\n');
    let file = lines.next().filter(|f| !f.is_empty())?;
    let index = lines.next()?.trim().parse::<u32>().ok()? & 0xFFFF;
    Some((file, index, lines.next().unwrap_or("")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fc_match_output_parses() {
        assert_eq!(
            parse("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf\n0\nDejaVu Sans"),
            Some((
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                0,
                "DejaVu Sans"
            ))
        );
        // A variable font's named instance: the face is the font's first.
        assert_eq!(
            parse("/usr/share/fonts/cantarell/Cantarell-VF.otf\n196608\nCantarell"),
            Some((
                "/usr/share/fonts/cantarell/Cantarell-VF.otf",
                0,
                "Cantarell"
            ))
        );
        assert_eq!(parse("/f.ttc\n2\n"), Some(("/f.ttc", 2, "")));
        assert_eq!(parse(""), None);
        assert_eq!(parse("/f.ttf\nx\nF"), None);
    }

    #[test]
    fn no_fc_match_is_no_font() {
        assert!(load_with(OsStr::new("catav-no-such-fc-match")).is_none());
    }
}
