//! About: the Mac's (`AboutSettings`), in the desktop's words: the name, the version, the
//! tagline, where the third-party notices are, the copyright.

use crate::ui::style::{self, GRID, SECTION};

/// About's lines, under the name: the version, then the Mac's tagline, the notices and the
/// copyright.
pub const TAGLINE: &str = "A little cat that types with you.";
pub const NOTICES: &str = "Third-party notices: THIRD-PARTY-NOTICES.txt next to the program";
pub const COPYRIGHT: &str = "© Catav contributors";

/// The space above the name.
const ABOVE: f32 = 6.0 * GRID;

/// About's page, for the app at `version`.
pub fn ui(ui: &mut egui::Ui, version: &str) {
    ui.vertical_centered(|ui| {
        ui.add_space(ABOVE);
        ui.label(egui::RichText::new("Catav").size(style::DISPLAY).strong());
        style::gap(ui, GRID);
        ui.label(egui::RichText::new(format!("Version {version}")).weak());
        ui.label(egui::RichText::new(TAGLINE).weak());
        style::gap(ui, SECTION);
        ui.label(egui::RichText::new(NOTICES).small().weak());
        ui.label(egui::RichText::new(COPYRIGHT).small().weak());
    });
}
