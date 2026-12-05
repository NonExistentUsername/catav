//! General (the Mac's `GeneralSettings`, its Cat section): the cat's size, the key pop-ups, and
//! how to move the cat. The hide shortcut and "Open at login" come with Task 7; the display
//! picker and "Hide when an app is in full screen" are the Mac's only (map §1.1).

use super::{caption, divider, group, heading, row, switch};
use crate::ui::{Action, Model};
use catav_shell::form::Change;
use catav_shell::prefs::CatSize;

/// How to move the cat (the Mac's "Hold ⌥ Option and drag…").
pub const MOVE_HINT: &str = "Hold Alt and drag the cat to move it";
/// The key pop-ups' switch.
pub const POPUPS: &str = "Show typed characters above keys";

/// General's page: what the person asked for.
pub fn ui(ui: &mut egui::Ui, model: &Model) -> Vec<Action> {
    let mut actions = vec![];
    heading(ui, "Cat");
    group(ui, |ui| {
        row(ui, "Size", |ui, label| {
            // Right to left: the largest last on screen, first here.
            ui.spacing_mut().item_spacing.x = 2.0;
            for size in CatSize::ALL.into_iter().rev() {
                let on = model.prefs.size == size;
                let response = ui.selectable_label(on, size.title()).labelled_by(label);
                if response.clicked() && !on {
                    actions.push(Action::Change(Change::Size(size)));
                }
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
    ui.add_space(4.0);
    caption(ui, MOVE_HINT);
    actions
}
