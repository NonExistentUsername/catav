//! The Settings window's view: the Mac's tabs (`Catav/UI/Settings/SettingsView.swift`), General
//! · Cat · Behavior · Privacy · About, General first. About is the Mac's, in the desktop's
//! words; the other tabs are filled in by Task 3.

use super::{Action, Model, View};

/// The window's title.
pub const TITLE: &str = "Catav Settings";
/// The window's size in points: the Mac's width (560 pt).
pub const SIZE: (f32, f32) = (560.0, 480.0);

/// A tab of the Settings window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    General,
    Cat,
    Behavior,
    Privacy,
    About,
}

impl Tab {
    /// In the tab bar's order.
    pub const ALL: [Tab; 5] = [
        Tab::General,
        Tab::Cat,
        Tab::Behavior,
        Tab::Privacy,
        Tab::About,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::General => "General",
            Tab::Cat => "Cat",
            Tab::Behavior => "Behavior",
            Tab::Privacy => "Privacy",
            Tab::About => "About",
        }
    }
}

/// About's lines, under the name: the version, then the Mac's tagline, the notices and the
/// copyright.
pub const TAGLINE: &str = "A little cat that types with you.";
pub const NOTICES: &str = "Third-party notices: THIRD-PARTY-NOTICES.txt next to the program";
pub const COPYRIGHT: &str = "© Catav contributors";

/// The Settings window: its tab bar and the open tab.
pub struct SettingsView {
    tab: Tab,
}

impl SettingsView {
    /// On General, as the Mac's opens.
    pub fn new() -> SettingsView {
        SettingsView { tab: Tab::General }
    }
}

impl Default for SettingsView {
    fn default() -> SettingsView {
        SettingsView::new()
    }
}

impl View for SettingsView {
    fn title(&self) -> &str {
        TITLE
    }

    fn size(&self) -> (f32, f32) {
        SIZE
    }

    fn ui(&mut self, ui: &mut egui::Ui, _model: &Model) -> Vec<Action> {
        egui::Panel::top("tabs").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                // Centred: the bar's own width, half of what's left before it.
                let width: f32 = Tab::ALL
                    .iter()
                    .map(|t| tab_width(ui, t.title()))
                    .sum::<f32>()
                    + ui.spacing().item_spacing.x * (Tab::ALL.len() - 1) as f32;
                let room = ui.available_width() - width;
                ui.add_space(if room > 0.0 { room / 2.0 } else { 0.0 });
                for tab in Tab::ALL {
                    ui.selectable_value(&mut self.tab, tab, tab.title());
                }
            });
            ui.add_space(6.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            if self.tab == Tab::About {
                about(ui);
            }
        });
        vec![]
    }
}

/// A tab button's width: its title and the button's padding.
fn tab_width(ui: &egui::Ui, title: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(
        title.to_string(),
        egui::TextStyle::Button.resolve(ui.style()),
        egui::Color32::PLACEHOLDER,
    );
    galley.size().x + 2.0 * ui.spacing().button_padding.x
}

/// About: the name, the version, the tagline, where the notices are, the copyright.
fn about(ui: &mut egui::Ui) {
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
