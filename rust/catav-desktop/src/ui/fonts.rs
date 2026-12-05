//! The windows' text (spike §6): the system's UI font, found by the cat's own font loader
//! (`catav-draw`'s: Segoe UI on Windows, fontconfig's `system-ui` on Linux), over the bundled
//! Noto Sans subset and its JIS glyphs, which fill in glyph by glyph what it lacks. egui's own
//! fonts are never built in (1.42 MB, spike §4).
//!
//! The bundled faces are the binary's own bytes (the cat's, shared). The system face is the
//! cat's mapped file, parsed when it loaded (no second lookup or read, and egui's parser, which
//! panics on a file it can't read, never sees an unchecked one), copied for egui when a window
//! opens (egui keeps owned or static bytes) and freed with the window.

use catav_draw::fonts::DesktopFonts;
use egui::{FontData, FontDefinitions, FontFamily};
use std::sync::Arc;

/// The system's UI face, as the cat's fonts hold it.
#[derive(Clone)]
pub struct FontSource(Arc<DesktopFonts>);

impl FontSource {
    /// The face the cat's text draws with, if it is a system one (`None` for the bundled fonts
    /// alone).
    pub fn of(fonts: &Arc<DesktopFonts>) -> Option<FontSource> {
        fonts
            .source()
            .system_face()
            .map(|_| FontSource(fonts.clone()))
    }
}

/// egui's fonts: the face of `system_ui`, if any, then the bundled Noto Sans and Noto Sans JP,
/// for proportional and monospace text alike.
pub fn definitions(system_ui: Option<FontSource>) -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let mut order = vec![];
    if let Some(FontSource(source)) = &system_ui
        && let Some((bytes, index)) = source.source().system_face()
    {
        let mut data = FontData::from_owned(bytes.to_vec());
        data.index = index;
        fonts.font_data.insert("system".into(), Arc::new(data));
        order.push("system".to_string());
    }
    for (name, bytes) in [
        ("noto", catav_draw::fonts::BUNDLED_LATIN),
        ("noto-jp", catav_draw::fonts::BUNDLED_JIS),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
        order.push(name.to_string());
    }
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts.families.insert(family, order.clone());
    }
    fonts
}
