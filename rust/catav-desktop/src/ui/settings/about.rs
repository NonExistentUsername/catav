//! About: the Mac's (`AboutSettings`), in the desktop's words: the name, the version, the
//! tagline, where the third-party notices are, the copyright.

/// About's lines, under the name: the version, then the Mac's tagline, the notices and the
/// copyright.
pub const TAGLINE: &str = "A little cat that types with you.";
pub const NOTICES: &str = "Third-party notices: THIRD-PARTY-NOTICES.txt next to the program";
pub const COPYRIGHT: &str = "© Catav contributors";

/// About's page.
pub fn ui(ui: &mut egui::Ui) {
    ui.vertical_centered(|ui| {
        ui.add_space(48.0);
        ui.label(egui::RichText::new("Catav").size(22.0).strong());
        ui.add_space(4.0);
        ui.label(egui::RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).weak());
        ui.label(egui::RichText::new(TAGLINE).weak());
        ui.add_space(20.0);
        ui.label(egui::RichText::new(NOTICES).small().weak());
        ui.add_space(6.0);
        ui.label(egui::RichText::new(COPYRIGHT).small().weak());
    });
}
