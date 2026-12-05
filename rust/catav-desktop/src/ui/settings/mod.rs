//! The Settings window's view: the Mac's tabs (`Catav/UI/Settings/SettingsView.swift`), General
//! · Cat · Behavior · Privacy · About, General first, in the desktop's words.
//!
//! - [`general`]: open at login, the cat's size, the key pop-ups, how to move the cat, the hide
//!   shortcut's recorder;
//! - [`cat`]: a live cat typing "hello there", its fur, eyes and keyboard, its accessory;
//! - [`behavior`]: one section per feature, generated from the core's catalog
//!   (`Desktop::sections`): a ▶ preview, the switch, the options while it is on;
//! - [`privacy`]: where the typing stays, the keyboard's access, password fields, statistics;
//! - [`about`]: the name, the version and the notices.
//!
//! Every control asks for an [`Action::Change`] (or [`Action::ResetStats`]); the app makes it
//! through `Cat::apply` and the next pass shows the new [`Model`].

pub mod about;
pub mod behavior;
pub mod cat;
pub mod general;
pub mod privacy;

use super::pane::{CatFonts, CatPane};
use super::{Action, Model, View};
use catav_core::behavior::module::ModuleID;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_shell::app::Desktop;
use catav_shell::prefs::AppPrefs;
use egui::{Align, Color32, Id, Layout, Response, RichText, Sense, Ui, WidgetInfo, WidgetType};

pub use about::{COPYRIGHT, NOTICES, TAGLINE};

/// The window's title.
pub const TITLE: &str = "Catav Settings";
/// The window's size in points: the Mac's width (560 pt).
pub const SIZE: (f32, f32) = (560.0, 560.0);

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

/// What the tabs make their cats with: the desktop's catalog and the cat's fonts.
pub struct Making<'a> {
    pub desktop: &'a Desktop,
    pub fonts: &'a CatFonts,
}

/// The Settings window: its tab bar and the open tab.
pub struct SettingsView {
    tab: Tab,
    desktop: Desktop,
    fonts: CatFonts,
    general: general::GeneralTab,
    cat: cat::CatTab,
    behavior: behavior::BehaviorTab,
    privacy: privacy::PrivacyTab,
}

impl SettingsView {
    /// On General, as the Mac's opens; its cats from `desktop`'s catalog, their text in `fonts`.
    pub fn new(desktop: Desktop, fonts: CatFonts) -> SettingsView {
        SettingsView {
            tab: Tab::General,
            desktop,
            fonts,
            general: general::GeneralTab::default(),
            cat: cat::CatTab::default(),
            behavior: behavior::BehaviorTab::default(),
            privacy: privacy::PrivacyTab::default(),
        }
    }

    /// With "Open at login" backed by `login` (the OS's, or a stand-in); without one General has
    /// no such switch.
    pub fn with_login(mut self, login: Box<dyn crate::autostart::LoginItem>) -> SettingsView {
        self.general = general::GeneralTab::with_login(login);
        self
    }

    /// On `tab`.
    pub fn on(mut self, tab: Tab) -> SettingsView {
        self.tab = tab;
        self
    }

    /// On Behavior, `module`'s first scene playing.
    pub fn previewing(mut self, module: ModuleID) -> SettingsView {
        self.tab = Tab::Behavior;
        self.behavior.open(module, None);
        self
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// The open tab becomes `tab`: the one left lets go of its cat and its questions (the Mac
    /// closes a preview when its tab goes). Whether General was left.
    fn select(&mut self, tab: Tab) -> bool {
        let left_general = tab != self.tab && self.tab == Tab::General;
        if tab != self.tab {
            self.general.leave();
            self.cat.leave();
            self.behavior.leave();
            self.privacy.leave();
            self.tab = tab;
        }
        left_general
    }
}

impl View for SettingsView {
    fn title(&self) -> &str {
        TITLE
    }

    fn size(&self) -> (f32, f32) {
        SIZE
    }

    fn ui(&mut self, ui: &mut Ui, model: &Model) -> Vec<Action> {
        let mut tab = self.tab;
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
                for t in Tab::ALL {
                    ui.selectable_value(&mut tab, t, t.title());
                }
            });
            ui.add_space(6.0);
        });
        // Leaving General while the recorder listens stops it: no chord typed elsewhere may become
        // the shortcut.
        let stop_recording = self.select(tab) && model.shortcut.recording;
        let making = Making {
            desktop: &self.desktop,
            fonts: &self.fonts,
        };
        let actions = egui::CentralPanel::default()
            .show(ui, |ui| match self.tab {
                Tab::General => self.general.ui(ui, model),
                Tab::Cat => self.cat.ui(ui, &making, model),
                Tab::Behavior => self.behavior.ui(ui, &making, model),
                Tab::Privacy => self.privacy.ui(ui, model),
                Tab::About => {
                    about::ui(ui);
                    vec![]
                }
            })
            .inner;
        let mut actions = actions;
        if stop_recording {
            actions.push(Action::Record(false));
        }
        // The app makes the change before the next pass, which shows it.
        if !actions.is_empty() {
            ui.ctx().request_repaint();
        }
        actions
    }

    fn pane(&mut self) -> Option<&mut CatPane> {
        match self.tab {
            Tab::Cat => self.cat.pane(),
            Tab::Behavior => self.behavior.pane(),
            _ => None,
        }
    }

    fn show_page(&mut self, name: &str) -> bool {
        match Tab::ALL
            .into_iter()
            .find(|t| t.title().eq_ignore_ascii_case(name))
        {
            Some(tab) => {
                self.select(tab);
                true
            }
            None => false,
        }
    }
}

/// A tab button's width: its title and the button's padding.
fn tab_width(ui: &Ui, title: &str) -> f32 {
    let galley = ui.painter().layout_no_wrap(
        title.to_string(),
        egui::TextStyle::Button.resolve(ui.style()),
        Color32::PLACEHOLDER,
    );
    galley.size().x + 2.0 * ui.spacing().button_padding.x
}

/// The keyboard's shape the person's cat has (an ISO one, once learned), for the tabs' cats.
fn keyboard(prefs: &AppPrefs) -> PhysicalLayout {
    crate::keys::layout_of(prefs)
}

// MARK: - The form's pieces (the Mac's grouped form, in egui)

/// A group's fill: lighter than the window in light mode, darker in dark.
pub fn group_fill(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_gray(38)
    } else {
        Color32::from_gray(255)
    }
}

/// A group of rows in a rounded box, as wide as there is room.
pub fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    egui::Frame::new()
        .fill(group_fill(ui))
        .stroke(stroke)
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A group's heading, above it.
pub fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(4.0);
    ui.label(RichText::new(text).strong());
    ui.add_space(2.0);
}

/// A line of small grey text that wraps (a footer, a footnote).
pub fn caption(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().weak());
}

/// A row of a group: `label` on the left, `control` on the right, given the label's id for the
/// control to be labelled by it (screen readers, the tests).
pub fn row<R>(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui, Id) -> R) -> R {
    ui.horizontal(|ui| {
        ui.set_min_height(24.0);
        let label = ui.label(label);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            control(ui, label.id)
        })
        .inner
    })
    .inner
}

/// A thin line between two rows of a group.
pub fn divider(ui: &mut Ui) {
    ui.add(egui::Separator::default().spacing(6.0));
}

/// A switch (the Mac's `.toggleStyle(.switch)`), `label` for screen readers and the tests:
/// clicked, the value it asks for.
pub fn switch(ui: &mut Ui, on: bool, label: &str) -> (Response, Option<bool>) {
    let size = egui::vec2(2.0, 1.1) * ui.spacing().interact_size.y;
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, on, label));
    let asked = response.clicked().then_some(!on);
    if ui.is_rect_visible(rect) {
        let how = ui.ctx().animate_bool_responsive(response.id, on);
        let visuals = ui.style().interact_selectable(&response, on);
        let rect = rect.expand(visuals.expansion);
        let radius = 0.5 * rect.height();
        let fill = if on {
            ui.visuals().selection.bg_fill
        } else {
            visuals.bg_fill
        };
        ui.painter().rect(
            rect,
            radius,
            fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how);
        let knob = if on {
            Color32::WHITE
        } else {
            visuals.fg_stroke.color
        };
        ui.painter().circle(
            egui::pos2(x, rect.center().y),
            0.75 * radius,
            knob,
            egui::Stroke::NONE,
        );
    }
    (response, asked)
}
