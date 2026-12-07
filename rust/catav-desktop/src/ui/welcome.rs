//! The first-run window: the Mac's onboarding (`Catav/UI/Onboarding/OnboardingView.swift`) in
//! four steps, dots and Back / Continue below, the last step's button Start:
//!
//! 1. **Hello**, "Meet your desk cat": the cat waving;
//! 2. **Keys**, "Let the cat see your keys": the three promises, then by OS. Linux: what the
//!    keyboard reader can do now (live, from the [`Model`]) and, if it can't, the README's udev
//!    commands as selectable text with a Copy button. Windows: the SmartScreen warning. Both:
//!    password fields are told on a best-effort basis;
//! 3. **Size**, "Pick a size": the cat typing "hi" and the Size control (General's, one
//!    function), which applies to the real cat at once;
//! 4. **Tips**, "You're all set": move it, stroke it, the tray.
//!
//! Only **Start** says the first run is done ([`Change::OnboardingDone`], then the window
//! closes). Closing the window any other way leaves it unsaid, and the window shows again at the
//! next launch (map §3, G19).
//!
//! The panes of steps 1 and 3 are drawn without egui ([`CatPane`]); a step's pane lives only
//! while the step shows. The window repaints only on input and when the keyboard's access
//! changes (the app wakes it): nothing is timed.

use super::pane::{CatFonts, CatPane};
use super::settings::general::{MOVE_HINT, size_picker};
use super::settings::privacy::{UDEV_COMMANDS, access_line, status};
use super::settings::{caption, group, row};
use super::stats::gold;
use super::{Action, Model, System, View};
use catav_draw::theme::CatTheme;
use catav_shell::app::Desktop;
use catav_shell::form::Change;
use catav_shell::prefs::AppPrefs;
use egui::{Align, Color32, CornerRadius, Layout, RichText, Sense, Ui, vec2};

pub const TITLE: &str = "Welcome to Catav";
/// The window's size in points: the Mac's 560 × 500, a little more room for the Linux keys.
pub const SIZE: (f32, f32) = (600.0, 500.0);

/// The step's heading and text.
pub const HELLO: &str = "Meet your desk cat";
pub const HELLO_TEXT: &str = "A little cat that lives in the corner of your screen and types along with you — the exact keys you press.";
pub const KEYS: &str = "Let the cat see your keys";
pub const KEYS_LINUX: &str = "To press the same keys as you, Catav needs to read the keyboard.";
pub const KEYS_WINDOWS: &str =
    "To press the same keys as you, Catav reads the keyboard. Windows asks for no permission.";
pub const PROMISES: [&str; 3] = [
    "Keys are only used to move the paws, in the moment.",
    "Nothing you type is ever saved or sent anywhere.",
    "In password fields the cat covers its eyes.",
];
pub const SMARTSCREEN: &str = "Windows may warn that Catav is from an unknown publisher (SmartScreen): choose More info → Run anyway.";
pub const BEST_EFFORT: &str = "Password fields are detected on a best-effort basis, so typed letters don't pop up by default.";
pub const README_NOTE: &str = "Let the person at this computer read the keyboards with the rule that comes with Catav, then log out and back in:";
pub const SIZE_HEADING: &str = "Pick a size";
pub const SIZE_TEXT: &str = "You can change this any time in Settings.";
pub const TIPS: &str = "You're all set";
pub const TIPS_TEXT: &str = "The cat is in the bottom-right corner. It naps when you step away and wakes up when you're back.";
pub const TIP_STROKE: &str = "Stroke its head";
pub const TIP_STROKE_DETAIL: &str = "to pet it.";
pub const TIP_TRAY: &str = "The tray icon has stats, naps and Settings";
pub const TIP_NO_TRAY: &str = "No tray? Launch Catav again to open Settings.";
pub const COPY: &str = "Copy";
pub const COPIED: &str = "Copied";
pub const BACK: &str = "Back";
pub const CONTINUE: &str = "Continue";
pub const START: &str = "Start";

/// The stage of the cat's panes, in points, and how wide the text runs.
const STAGE: f32 = 220.0;
const TEXT_WIDTH: f32 = 460.0;
/// The most a cat is drawn wide on the Size step (the Mac's), and its scale up from the size.
const SIZE_MAX: f64 = 248.0;
const SIZE_SCALE: f64 = 1.25;
/// The cat on the Hello step.
const HELLO_WIDTH: f64 = 248.0;

/// Whether the window shows as the app starts: until Start has said the first run is done, and
/// never in the probe (it runs on defaults and writes nothing).
pub fn due(prefs: &AppPrefs, probe: bool) -> bool {
    !prefs.onboarding_done && !probe
}

/// A step of the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Hello,
    Keys,
    Size,
    Tips,
}

impl Step {
    pub const ALL: [Step; 4] = [Step::Hello, Step::Keys, Step::Size, Step::Tips];

    fn index(self) -> usize {
        Step::ALL.iter().position(|s| *s == self).unwrap_or(0)
    }

    fn next(self) -> Option<Step> {
        Step::ALL.get(self.index() + 1).copied()
    }

    fn back(self) -> Option<Step> {
        self.index().checked_sub(1).map(|i| Step::ALL[i])
    }
}

/// The first-run window.
pub struct WelcomeView {
    step: Step,
    desktop: Desktop,
    fonts: CatFonts,
    /// The cat of the Hello and Size steps; gone with the step.
    pane: Option<CatPane>,
    /// The look and pop-ups switch the pane was last given.
    given: Option<(CatTheme, bool)>,
    /// Copy was clicked since the step came.
    copied: bool,
}

impl WelcomeView {
    /// On Hello; its cats from `desktop`'s catalog, their text in `fonts`.
    pub fn new(desktop: Desktop, fonts: CatFonts) -> WelcomeView {
        WelcomeView {
            step: Step::Hello,
            desktop,
            fonts,
            pane: None,
            given: None,
            copied: false,
        }
    }

    /// On `step`.
    pub fn on(mut self, step: Step) -> WelcomeView {
        self.go(step);
        self
    }

    pub fn step(&self) -> Step {
        self.step
    }

    /// Another step shows: the old one's cat goes.
    fn go(&mut self, step: Step) {
        if step != self.step {
            self.step = step;
            self.pane = None;
            self.given = None;
            self.copied = false;
        }
    }

    /// The step's cat, made at its first layout and given the person's look, pop-ups and keycap
    /// labels; the rectangle placed under `ui`'s cursor. Hello's waves, Size's types "hi" at the
    /// width the chosen size has.
    fn stage(&mut self, ui: &mut Ui, model: &Model) {
        let prefs = &model.prefs;
        let layout = crate::keys::layout_of(prefs);
        let (desktop, fonts) = (&self.desktop, &self.fonts);
        let width = match self.step {
            Step::Size => catav_core::math::min(prefs.size.width() * SIZE_SCALE, SIZE_MAX),
            _ => HELLO_WIDTH,
        };
        let step = self.step;
        let pane = self.pane.get_or_insert_with(|| match step {
            Step::Size => CatPane::typing(desktop, prefs, layout, fonts.clone(), width, "hi"),
            _ => CatPane::wave(desktop, prefs, layout, fonts.clone(), width),
        });
        pane.set_width(width);
        let now = (prefs.theme, prefs.show_key_popups);
        match self.given {
            Some(given) if given == now => {}
            Some(_) => {
                pane.set_theme(prefs.theme);
                pane.set_show_popups(prefs.show_key_popups);
            }
            None => {}
        }
        self.given = Some(now);
        pane.give_labels(&model.labels);
        let behind = ui.visuals().panel_fill;
        let room = ui.available_width();
        ui.allocate_ui(vec2(if room < 420.0 { room } else { 420.0 }, STAGE), |ui| {
            pane.place(ui, STAGE, behind);
        });
    }

    /// Step 2's body under the promises: by OS.
    fn keys_access(&mut self, ui: &mut Ui, model: &Model) {
        match model.system {
            System::Linux => {
                let (ok, text) = access_line(model.keyboard);
                status(ui, ok, text);
                if matches!(
                    model.keyboard,
                    Some(
                        crate::keys::KeyboardAccess::Denied
                            | crate::keys::KeyboardAccess::NoDevices
                    )
                ) {
                    caption(ui, README_NOTE);
                    group(ui, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(UDEV_COMMANDS).monospace().small())
                                .selectable(true),
                        );
                        let label = if self.copied { COPIED } else { COPY };
                        // One row's height, not all that is left.
                        ui.horizontal(|ui| {
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui.button(label).clicked() {
                                    ui.ctx().copy_text(UDEV_COMMANDS.to_string());
                                    self.copied = true;
                                }
                            });
                        });
                    });
                }
            }
            System::Windows => caption(ui, SMARTSCREEN),
        }
        caption(ui, BEST_EFFORT);
    }
}

impl View for WelcomeView {
    fn title(&self) -> &str {
        TITLE
    }

    fn size(&self) -> (f32, f32) {
        SIZE
    }

    fn ui(&mut self, ui: &mut Ui, model: &Model) -> Vec<Action> {
        let mut actions = vec![];
        let mut go = None;
        let was_copied = self.copied;
        egui::Panel::bottom("footer").show(ui, |ui| {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                dots(ui, self.step);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let last = self.step.next().is_none();
                    let primary = egui::Button::new(
                        RichText::new(if last { START } else { CONTINUE }).color(Color32::WHITE),
                    )
                    .fill(accent(ui))
                    .min_size(vec2(84.0, 28.0));
                    if ui.add(primary).clicked() {
                        match self.step.next() {
                            Some(next) => go = Some(next),
                            None => {
                                actions.push(Action::Change(Change::OnboardingDone));
                                actions.push(Action::Close);
                            }
                        }
                    }
                    if let Some(back) = self.step.back()
                        && ui
                            .add(egui::Button::new(BACK).min_size(vec2(72.0, 28.0)))
                            .clicked()
                    {
                        go = Some(back);
                    }
                });
            });
            ui.add_space(12.0);
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                match self.step {
                    Step::Hello => {
                        self.stage(ui, model);
                        text(ui, HELLO, HELLO_TEXT);
                    }
                    Step::Keys => {
                        let intro = match model.system {
                            System::Linux => KEYS_LINUX,
                            System::Windows => KEYS_WINDOWS,
                        };
                        text(ui, KEYS, intro);
                        ui.scope(|ui| {
                            ui.set_max_width(TEXT_WIDTH);
                            group(ui, |ui| {
                                for promise in PROMISES {
                                    ui.horizontal(|ui| {
                                        bullet(ui);
                                        ui.label(promise);
                                    });
                                }
                            });
                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                self.keys_access(ui, model);
                            });
                        });
                    }
                    Step::Size => {
                        self.stage(ui, model);
                        text(ui, SIZE_HEADING, SIZE_TEXT);
                        ui.scope(|ui| {
                            ui.set_max_width(300.0);
                            group(ui, |ui| {
                                row(ui, "Size", |ui, label| {
                                    if let Some(size) = size_picker(ui, model.prefs.size, label) {
                                        actions.push(Action::Change(Change::Size(size)));
                                    }
                                });
                            });
                        });
                    }
                    Step::Tips => {
                        text(ui, TIPS, TIPS_TEXT);
                        ui.scope(|ui| {
                            ui.set_max_width(TEXT_WIDTH);
                            group(ui, |ui| {
                                tip(ui, MOVE_HINT, None);
                                tip(ui, TIP_STROKE, Some(TIP_STROKE_DETAIL));
                                tip(ui, TIP_TRAY, None);
                                if model.system == System::Linux {
                                    tip(ui, TIP_NO_TRAY, None);
                                }
                            });
                        });
                    }
                }
            });
        });
        if let Some(step) = go {
            self.go(step);
        }
        // The app makes a change before the next pass, which shows it; a step shows at the next.
        if go.is_some() || self.copied != was_copied || !actions.is_empty() {
            ui.ctx().request_repaint();
        }
        actions
    }

    fn pane(&mut self) -> Option<&mut CatPane> {
        self.pane.as_mut()
    }
}

/// The primary button's fill: egui's selection colour where white text reads on it (dark), its
/// darker stroke colour where the fill is pale (light).
fn accent(ui: &Ui) -> Color32 {
    let selection = ui.visuals().selection;
    if ui.visuals().dark_mode {
        selection.bg_fill
    } else {
        selection.stroke.color
    }
}

/// A step's heading and its text, centred.
fn text(ui: &mut Ui, title: &str, message: &str) {
    ui.label(RichText::new(title).size(24.0).strong());
    ui.scope(|ui| {
        ui.set_max_width(TEXT_WIDTH);
        ui.label(RichText::new(message).weak());
    });
}

/// A gold dot before a promise or tip.
fn bullet(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
    let gold = gold(ui.visuals().dark_mode);
    ui.painter().circle_filled(rect.center(), 3.5, gold);
}

/// A line of the tips: `title`, and `detail` after it in grey.
fn tip(ui: &mut Ui, title: &str, detail: Option<&str>) {
    ui.horizontal_wrapped(|ui| {
        bullet(ui);
        ui.label(title);
        if let Some(detail) = detail {
            ui.label(RichText::new(detail).weak());
        }
    });
}

/// The step's dots: the current one a longer capsule.
fn dots(ui: &mut Ui, at: Step) {
    let (rect, response) = ui.allocate_exact_size(vec2(16.0 + 3.0 * 14.0, 28.0), Sense::hover());
    let ink = ui.visuals().text_color();
    let mut x = rect.left();
    for step in Step::ALL {
        let width = if step == at { 16.0 } else { 7.0 };
        let colour = if step == at {
            ink
        } else {
            ink.gamma_multiply(0.18)
        };
        let bar = egui::Rect::from_min_size(egui::pos2(x, rect.center().y - 3.5), vec2(width, 7.0));
        ui.painter().rect_filled(bar, CornerRadius::same(4), colour);
        x += width + 7.0;
    }
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Label,
            true,
            format!("Step {} of {}", at.index() + 1, Step::ALL.len()),
        )
    });
}
