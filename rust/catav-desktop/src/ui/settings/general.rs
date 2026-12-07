//! General (the Mac's `GeneralSettings`): "Open at login", the cat's size and key pop-ups and how
//! to move the cat, and the hide shortcut's recorder. The display picker and "Hide when an app is
//! in full screen" are the Mac's only (map §1.1).
//!
//! - **Open at login** is the OS's own state ([`LoginItem`]), read each time the tab opens and
//!   again after each change; a change that fails says why beside the switch.
//! - **Show or hide the cat** shows the shortcut ("Ctrl+Alt+Win+C"), [Record] and [Clear]. Record
//!   asks the app to take the next chord from the keys it reads (`Action::Record`); the app puts
//!   the result in the model (`Model::shortcut`), with a note if the chord isn't one or another
//!   app has it.

use super::{divider, footer, group, heading, row, switch};
use crate::autostart::LoginItem;
use crate::ui::style;
use crate::ui::{Action, Model, System};
use catav_shell::form::Change;
use catav_shell::prefs::CatSize;
use catav_shell::shortcut::Os;
use egui::RichText;

/// How to move the cat (the Mac's "Hold ⌥ Option and drag…").
pub const MOVE_HINT: &str = "Hold Alt and drag the cat to move it";
/// The key pop-ups' switch.
pub const POPUPS: &str = "Show typed characters above keys";
/// The launch-at-login switch.
pub const LOGIN: &str = "Open at login";
/// The hide shortcut's row.
pub const SHORTCUT: &str = "Show or hide the cat";
/// What the shortcut box says while recording.
pub const RECORDING: &str = "Type a shortcut…";
/// What it says with no shortcut.
pub const NO_SHORTCUT: &str = "None";

/// The OS's words for the shortcut's keys.
pub fn os_of(system: System) -> Os {
    match system {
        System::Windows => Os::Windows,
        System::Linux => Os::Linux,
    }
}

/// The tab's own state: the login item, as read from the OS.
#[derive(Default)]
pub struct GeneralTab {
    /// The OS's login item; none (no switch is shown) where a test has no stand-in for it.
    login: Option<Box<dyn LoginItem>>,
    /// Whether it was on when last read.
    on: bool,
    /// Read since the tab opened.
    read: bool,
    /// Why the last change failed.
    error: Option<String>,
}

impl GeneralTab {
    pub fn with_login(login: Box<dyn LoginItem>) -> GeneralTab {
        GeneralTab {
            login: Some(login),
            ..GeneralTab::default()
        }
    }

    /// The tab closed: it reads the OS again when it opens.
    pub fn leave(&mut self) {
        self.read = false;
        self.error = None;
    }

    /// General's page: what the person asked for.
    pub fn ui(&mut self, ui: &mut egui::Ui, model: &Model) -> Vec<Action> {
        let mut actions = vec![];
        if !self.read
            && let Some(login) = &mut self.login
        {
            self.on = login.is_enabled();
            self.read = true;
        }
        if self.login.is_some() {
            group(ui, |ui| self.login_row(ui));
        }
        heading(ui, "Cat");
        group(ui, |ui| {
            row(ui, "Size", |ui, label| {
                if let Some(size) = size_picker(ui, model.prefs.size, label) {
                    actions.push(Action::Change(Change::Size(size)));
                }
            });
            divider(ui);
            row(ui, POPUPS, |ui, label| {
                let on = model.prefs.show_key_popups;
                let (response, asked) = switch(ui, on, POPUPS);
                let _ = response.labelled_by(label);
                if let Some(on) = asked {
                    actions.push(Action::Change(Change::ShowPopups(on)));
                }
            });
        });
        footer(ui, MOVE_HINT);
        heading(ui, "Visibility");
        group(ui, |ui| shortcut_row(ui, model, &mut actions));
        actions
    }

    /// "Open at login", its switch and, below it, why a change failed.
    fn login_row(&mut self, ui: &mut egui::Ui) {
        let Some(login) = &mut self.login else {
            return;
        };
        let on = self.on;
        row(ui, LOGIN, |ui, label| {
            let (response, asked) = switch(ui, on, LOGIN);
            let _ = response.labelled_by(label);
            if let Some(want) = asked {
                self.error = login
                    .set(want)
                    .err()
                    .map(|e| format!("Couldn't change it: {e}"));
                self.on = login.is_enabled();
            }
        });
        if let Some(error) = &self.error {
            ui.label(
                RichText::new(error)
                    .small()
                    .color(style::colours(ui).warning),
            );
        }
    }
}

/// The size choices, a segmented picker (smallest first): the size the person picked other than
/// `current`, if they did. Labelled by `label`.
pub fn size_picker(ui: &mut egui::Ui, current: CatSize, label: egui::Id) -> Option<CatSize> {
    let titles = CatSize::ALL.map(CatSize::title);
    let at = CatSize::ALL.iter().position(|s| *s == current).unwrap_or(0);
    style::segmented(ui, &titles, at, Some(label)).map(|i| CatSize::ALL[i])
}

/// The recorder: the shortcut, [Record] (while recording, [Cancel]) and [Clear].
fn shortcut_row(ui: &mut egui::Ui, model: &Model, actions: &mut Vec<Action>) {
    let state = &model.shortcut;
    let os = os_of(model.system);
    row(ui, SHORTCUT, |ui, label| {
        // Right to left: Clear, Record, then the shortcut.
        let set = model.prefs.hide_shortcut.is_some();
        let clear = ui.add_enabled(set, egui::Button::new("Clear"));
        if clear.clicked() {
            actions.push(Action::Record(false));
            actions.push(Action::Change(Change::HideShortcut(None)));
        }
        let record = ui.button(if state.recording { "Cancel" } else { "Record" });
        if record.clicked() {
            actions.push(Action::Record(!state.recording));
        }
        let text = match (state.recording, model.prefs.hide_shortcut) {
            (true, _) => RECORDING.to_string(),
            (false, Some(s)) => s.label(os),
            (false, None) => NO_SHORTCUT.to_string(),
        };
        let text = if state.recording || !set {
            RichText::new(text).weak()
        } else {
            RichText::new(text).strong()
        };
        let _ = ui.label(text).labelled_by(label);
    });
    if let Some(note) = state.note {
        ui.label(
            RichText::new(note.text(os))
                .small()
                .color(style::colours(ui).warning),
        );
    }
}
