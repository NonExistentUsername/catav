//! Privacy (the Mac's `PrivacySettings`), in the desktop's words: where the typing stays; what
//! the keyboard reader can do (`KeyboardAccess`; on Linux, how to let it read the keyboards:
//! the README's udev rule); what the password-field watcher can do (`Detection`, best effort on
//! Windows and Linux); "Reset Statistics…", asked twice. "Hide Catav in screenshots" is the
//! Mac's only (map §1.1).

use super::{caption, group, heading, row};
use crate::keys::KeyboardAccess;
use crate::secure::Detection;
use crate::ui::style::{self, GAP, GRID, HALF};
use crate::ui::{Action, Model, System};
use egui::{Color32, RichText, Sense, Ui, vec2};

pub const PROMISE: &str = "Your typing stays on this computer";
pub const PROMISE_DETAIL: &str =
    "Catav uses keys only to move the paws. Nothing is saved or sent — only daily counts.";
/// The README's commands that install the keyboard rule (Linux).
pub const UDEV_COMMANDS: &str = "sudo cp catav-desktop/70-catav-input.rules /etc/udev/rules.d/\n\
     sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=input";
/// The commands when a package has put the rule in place: only the reload.
pub const UDEV_RELOAD: &str =
    "sudo udevadm control --reload && sudo udevadm trigger --subsystem-match=input";
/// Where the packages put the rule, and where the README's commands copy it.
const RULE_PATHS: [&str; 2] = [
    "/usr/lib/udev/rules.d/70-catav-input.rules",
    "/etc/udev/rules.d/70-catav-input.rules",
];

/// The commands that let the cat read the keyboards: the README's, or, if a package installed the
/// rule, only the reload.
pub fn udev_commands(rule_installed: bool) -> &'static str {
    if rule_installed {
        UDEV_RELOAD
    } else {
        UDEV_COMMANDS
    }
}

/// Whether the rule is in place already (a package, or the README's copy).
pub fn rule_installed() -> bool {
    RULE_PATHS
        .iter()
        .any(|path| std::path::Path::new(path).exists())
}

pub const RESET: &str = "Reset Statistics…";
pub const RESET_QUESTION: &str = "Reset all typing statistics?";
pub const RESET_DETAIL: &str =
    "Your daily key counts, speed and streak will be erased. This can't be undone.";
pub const RESET_CONFIRM: &str = "Reset Statistics";

/// The tab's question, while it is asked.
#[derive(Default)]
pub struct PrivacyTab {
    confirming: bool,
}

impl PrivacyTab {
    /// The tab closed: the question goes unanswered.
    pub fn leave(&mut self) {
        self.confirming = false;
    }

    pub fn ui(&mut self, ui: &mut Ui, model: &Model) -> Vec<Action> {
        let mut actions = vec![];
        let asking = self.confirming;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                group(ui, |ui| {
                    ui.label(RichText::new(PROMISE).strong().size(style::TITLE));
                    ui.label(RichText::new(PROMISE_DETAIL).weak());
                });

                heading(ui, "Keyboard Access");
                group(ui, |ui| keyboard(ui, model));

                heading(ui, "Password Fields");
                group(ui, |ui| password_fields(ui, model));

                style::gap(ui, GAP);
                group(ui, |ui| {
                    if !self.confirming {
                        row(ui, "Statistics", |ui, _| {
                            if ui.button(RESET).clicked() {
                                self.confirming = true;
                            }
                        });
                        return;
                    }
                    ui.label(RichText::new(RESET_QUESTION).strong());
                    ui.label(RichText::new(RESET_DETAIL).weak());
                    ui.add_space(HALF);
                    ui.horizontal(|ui| {
                        let danger = style::colours(ui).danger;
                        let size = egui::Vec2::ZERO;
                        if style::filled_button(ui, RESET_CONFIRM, danger, size).clicked() {
                            self.confirming = false;
                            actions.push(Action::ResetStats);
                        }
                        if ui.button("Cancel").clicked() {
                            self.confirming = false;
                        }
                    });
                });
                style::follow_focus(ui);
            });
        // The question shown or gone at the next pass.
        if self.confirming != asking {
            ui.ctx().request_repaint();
        }
        actions
    }
}

/// A line with a coloured dot before it: green when all is well, orange when not.
pub fn status(ui: &mut Ui, ok: bool, text: &str) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(GRID, GRID), Sense::hover());
        let colour = if ok {
            Color32::from_rgb(0x34, 0xC7, 0x59)
        } else {
            Color32::from_rgb(0xFF, 0x9F, 0x0A)
        };
        ui.painter().circle_filled(rect.center(), 4.5, colour);
        ui.add(egui::Label::new(text).wrap());
    });
}

/// Above the commands: what they do.
pub const UDEV_NOTE: &str = "Let the person at this computer read the keyboards with the rule that comes with Catav, \
     then log out and back in:";
/// Above the commands when the rule is installed already.
pub const UDEV_NOTE_INSTALLED: &str =
    "The rule that comes with Catav is installed. Reload the rules, or log out and back in:";
/// The note above the commands.
pub fn udev_note(rule_installed: bool) -> &'static str {
    if rule_installed {
        UDEV_NOTE_INSTALLED
    } else {
        UDEV_NOTE
    }
}
/// Below them: what they grant (the README's "Be aware what that grants").
pub const UDEV_WARNING: &str =
    "Every program you run can then read and type keys, not only Catav. The README says more.";
pub const COPY: &str = "Copy";
pub const COPIED: &str = "Copied";

/// How to let the cat read the keyboards on Linux, for every place that says so: the note, the
/// README's commands as selectable text, a Copy button if `copied` is given (it says whether the
/// commands were copied since), and the warning of what they grant.
pub fn linux_help(ui: &mut Ui, copied: Option<&mut bool>, rule_installed: bool) {
    let commands = udev_commands(rule_installed);
    caption(ui, udev_note(rule_installed));
    ui.add(egui::Label::new(RichText::new(commands).monospace().small()).selectable(true));
    if let Some(copied) = copied {
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(if *copied { COPIED } else { COPY }).clicked() {
                    ui.ctx().copy_text(commands.to_string());
                    *copied = true;
                }
            });
        });
    }
    caption(ui, UDEV_WARNING);
}

/// Whether the keyboard can be read and what to say of it, from the reader's state (`None`:
/// it hasn't looked yet).
pub fn access_line(access: Option<KeyboardAccess>) -> (bool, &'static str) {
    match access {
        Some(KeyboardAccess::Ok) => (true, "Catav can read the keyboard"),
        Some(KeyboardAccess::NoDevices) => (false, "No keyboard found"),
        Some(KeyboardAccess::Denied) => (false, "Catav can't read the keyboard"),
        None => (false, "Looking for the keyboard…"),
    }
}

/// What the keyboard reader can do, and on Linux how to let it.
fn keyboard(ui: &mut Ui, model: &Model) {
    let (ok, text) = access_line(model.keyboard);
    status(ui, ok, text);
    if ok {
        return;
    }
    match model.system {
        System::Linux => linux_help(ui, None, model.rule_installed),
        System::Windows => {
            if model.keyboard == Some(KeyboardAccess::Denied) {
                caption(ui, "Quit Catav and start it again.");
            }
        }
    }
}

/// What the password-field watcher can do, and how far to trust it.
fn password_fields(ui: &mut Ui, model: &Model) {
    let (ok, text) = match model.detection {
        Some(Detection::Watching) => (
            true,
            "In a password field the cat covers its eyes, and the keys typed there don't reach it.",
        ),
        Some(Detection::Unavailable) => (
            false,
            "Password fields can't be told here: their keys reach the cat like any others.",
        ),
        None => (false, "Looking for password fields…"),
    };
    status(ui, ok, text);
    let detail = match model.system {
        System::Windows => {
            "Detection is best effort: it works in most apps and browsers, but not in console \
             password prompts. Use Pause Typing Along in the tray there."
        }
        System::Linux => {
            "Detection is best effort: it works in GTK and Qt apps, but not in browsers, \
             terminals or console password prompts. Use Pause Typing Along in the tray there."
        }
    };
    caption(ui, detail);
}
