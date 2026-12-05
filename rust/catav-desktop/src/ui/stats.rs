//! The statistics window: the Mac's menu bar popover (`Catav/UI/MenuBarView.swift`), 304 pt wide.
//! From the top:
//! - the header: "Catav", what the cat is doing (or "Hidden"), and the Show Cat switch;
//! - notices: the keyboard can't be read, a password field has the focus ("Not looking");
//! - three tiles: Keys Today, WPM (and the day's average), Day Streak;
//! - "This Week": seven bars, today's in gold, the others in the text colour; hovering one says
//!   "Tue · 1,234 keys";
//! - on Mondays, last week's recap;
//! - rows: Pause Typing Along, Nap Now (only while Sleep is on, and the cat shows), Settings…,
//!   Quit Catav.
//!
//! The figures come with the [`Model`] (`Model::stats`) each pass. The window repaints every 2 s
//! (the Mac's `sampleTyping` refresh), and only if the model changed, so a quiet window costs a
//! comparison every 2 s and nothing else. It is a popover: the host gives it no frame, opens it
//! next to the tray icon and closes it when it loses the focus; Escape closes it too.

use super::settings::{group_fill, switch};
use super::{Action, Model, StatsData, View};
use crate::keys::KeyboardAccess;
use crate::tray::KEYBOARD_NOTICE;
use catav_core::modules::sleep::sleep_module::SleepModule;
use catav_shell::form::Change;
use catav_shell::stats::{Bar, format_count, format_wpm, recap_line};
use egui::{Align, Color32, CornerRadius, FontId, Key, Layout, RichText, Sense, Ui, vec2};
use std::time::{Duration, Instant};

pub const TITLE: &str = "Catav";
/// The window's width in points: the Mac's popover.
pub const WIDTH: f32 = 304.0;
/// How often the figures are looked at again while the window is open.
pub const REFRESH: Duration = Duration::from_secs(2);
/// Shown when a password field has the focus.
pub const NOT_LOOKING: &str = "Not looking — a password field has focus";
pub const SHOW_HELP: &str = "Show or hide the cat";

/// The padding around the content.
const PAD: f32 = 14.0;
/// The chart's bars' height at most, and its weekday labels' row.
const BARS: f32 = 46.0;
const LABELS: f32 = 16.0;
/// A row of the list's height.
const ROW: f32 = 30.0;

/// The gold of today's bar (the Mac's `catavGoldFill`).
pub fn gold(dark: bool) -> Color32 {
    if dark {
        Color32::from_rgb(0xE9, 0xD8, 0x5A)
    } else {
        Color32::from_rgb(0xE0, 0xA8, 0x00)
    }
}

/// What hovering a bar says: "Tue · 1,234 keys".
pub fn hover_label(bar: &Bar) -> String {
    format!("{} · {} keys", bar.label, format_count(bar.keys))
}

/// Whether the keyboard can't be read (the Mac's `needsAccess`): the figures are dimmed.
fn needs_access(model: &Model) -> bool {
    matches!(
        model.keyboard,
        Some(KeyboardAccess::Denied | KeyboardAccess::NoDevices)
    )
}

/// Whether Nap Now is offered: Sleep is on.
fn naps(model: &Model) -> bool {
    model.modules.is_on(&SleepModule)
}

/// The statistics window.
pub struct StatsView {
    /// The window's height, from what it shows.
    height: f32,
    /// The model of the last pass, to see if the figures changed.
    shown: Option<Model>,
    /// When the figures are next looked at.
    look_at: Instant,
}

/// The window's height in points for what `model` shows (its notices, the recap, Nap Now).
fn height_for(model: &Model) -> f32 {
    let data = model.stats.as_ref();
    // The Mac hides the recap while the keyboard can't be read.
    let recap = !needs_access(model)
        && data
            .and_then(|s| s.report.as_ref())
            .is_some_and(|r| r.recap.is_some());
    let rows = 3 + usize::from(naps(model));
    2.0 * PAD
        + 36.0 // the header
        + 10.0
        + if needs_access(model) { 64.0 } else { 0.0 }
        + if data.is_some_and(|s| s.gated) { 48.0 } else { 0.0 }
        + 58.0 + 10.0 // the tiles
        + 14.0 + BARS + LABELS + 10.0 // the chart
        + if recap { 62.0 } else { 0.0 }
        + 2.0 + rows as f32 * ROW + 10.0
}

impl StatsView {
    /// The window for `model`.
    pub fn new(model: &Model) -> StatsView {
        StatsView {
            height: height_for(model),
            shown: None,
            look_at: Instant::now() + REFRESH,
        }
    }
}

impl View for StatsView {
    fn title(&self) -> &str {
        TITLE
    }

    fn size(&self) -> (f32, f32) {
        (WIDTH, self.height)
    }

    fn popover(&self) -> bool {
        true
    }

    fn ui(&mut self, ui: &mut Ui, model: &Model) -> Vec<Action> {
        let mut actions = vec![];
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            actions.push(Action::Close);
        }
        if self.shown.as_ref() != Some(model) {
            self.shown = Some(model.clone());
            // A notice or the recap came or went: the host sizes the window again.
            self.height = height_for(model);
        }
        self.look_at = Instant::now() + REFRESH;
        let frame = egui::Frame::new()
            .fill(ui.visuals().panel_fill)
            .inner_margin(PAD as i8);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 10.0);
            let empty = StatsData::default();
            let data = model.stats.as_ref().unwrap_or(&empty);
            actions.extend(header(ui, model, data));
            notices(ui, model, data);
            let dim = needs_access(model);
            ui.scope(|ui| {
                if dim {
                    ui.multiply_opacity(0.45);
                }
                tiles(ui, data);
                chart(ui, data);
            });
            if let Some(recap) = data.report.as_ref().and_then(|r| r.recap.as_ref())
                && !dim
            {
                card(ui, "Last week", &recap_line(recap));
            }
            ui.separator();
            actions.extend(rows(ui, model));
        });
        actions
    }

    fn wants_repaint(&self, _now: Instant) -> Option<Instant> {
        Some(self.look_at)
    }

    fn changed(&mut self, model: &Model, now: Instant) -> bool {
        self.look_at = now + REFRESH;
        self.shown.as_ref() != Some(model)
    }
}

/// "Catav" and what the cat is doing, with the Show Cat switch.
fn header(ui: &mut Ui, model: &Model, data: &StatsData) -> Vec<Action> {
    let mut actions = vec![];
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.label(RichText::new(TITLE).strong().size(16.0));
            let status = if model.prefs.cat_visible {
                data.status.as_str()
            } else {
                "Hidden"
            };
            ui.label(RichText::new(status).weak());
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (response, asked) = switch(ui, model.prefs.cat_visible, "Show Cat");
            response.on_hover_text(SHOW_HELP);
            if let Some(on) = asked {
                actions.push(Action::Change(Change::Visible(on)));
            }
        });
    });
    actions
}

/// A line each for the keyboard that can't be read and a closed gate.
fn notices(ui: &mut Ui, model: &Model, data: &StatsData) {
    if needs_access(model) {
        card(ui, "Keyboard access needed", KEYBOARD_NOTICE);
    }
    if data.gated {
        card(ui, NOT_LOOKING, "");
    }
}

/// A rounded box with a title and a line under it.
fn card(ui: &mut Ui, title: &str, line: &str) {
    let width = ui.available_width();
    egui::Frame::new()
        .fill(group_fill(ui))
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.set_width(width - 22.0);
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(title).strong());
            if !line.is_empty() {
                ui.label(RichText::new(line).small().weak());
            }
        });
}

/// Keys Today, WPM and Day Streak.
fn tiles(ui: &mut Ui, data: &StatsData) {
    let today = data.report.as_ref().map(|r| &r.today);
    let average = today.and_then(|d| d.average_wpm());
    let keys = today.map_or(0, |d| d.keys);
    let streak = data.report.as_ref().map_or(0, |r| r.streak);
    let avg = average.map(|a| format!("avg {}", a.round() as i64));
    let tiles = [
        ("Keys Today", format_count(keys), None),
        ("WPM", format_wpm(data.wpm.or(average)), avg),
        ("Day Streak", streak.to_string(), None),
    ];
    let gap = 8.0;
    let width = (ui.available_width() - 2.0 * gap) / 3.0;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (label, value, detail) in tiles {
            tile(ui, width, label, &value, detail.as_deref());
        }
    });
}

fn tile(ui: &mut Ui, width: f32, label: &str, value: &str, detail: Option<&str>) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 58.0), Sense::hover());
    let fill = group_fill(ui);
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    ui.painter()
        .rect(rect, 10.0, fill, stroke, egui::StrokeKind::Inside);
    let weak = ui.visuals().weak_text_color();
    let mut inner = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(10.0, 7.0)))
            .layout(Layout::top_down(Align::Min)),
    );
    inner.spacing_mut().item_spacing.y = 0.0;
    inner.horizontal(|ui| {
        ui.label(RichText::new(label).size(11.0).color(weak));
        if let Some(detail) = detail {
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                ui.label(
                    RichText::new(detail)
                        .size(10.0)
                        .color(weak.gamma_multiply(0.8)),
                );
            });
        }
    });
    inner.label(RichText::new(value).size(22.0));
}

/// "This Week": a bar a day, oldest first.
fn chart(ui: &mut Ui, data: &StatsData) {
    ui.spacing_mut().item_spacing.y = 6.0;
    ui.label(
        RichText::new("This Week")
            .small()
            .strong()
            .color(ui.visuals().weak_text_color()),
    );
    let bars = data.report.as_ref().map(|r| r.bars());
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), BARS + LABELS), Sense::hover());
    let Some(bars) = bars else {
        return;
    };
    let dark = ui.visuals().dark_mode;
    let text = ui.visuals().text_color();
    let others = text.gamma_multiply(if dark { 0.28 } else { 0.22 });
    let weak = ui.visuals().weak_text_color();
    let most = bars.iter().map(|b| b.keys).max().unwrap_or(0).max(1) as f32;
    let column = rect.width() / 7.0;
    for (i, bar) in bars.iter().enumerate() {
        let x0 = rect.left() + column * i as f32;
        let slot =
            egui::Rect::from_min_size(egui::pos2(x0, rect.top()), vec2(column, rect.height()));
        let share = bar.keys as f32 / most * BARS;
        // A day with no keys is a stub, not nothing.
        let height = if share < 2.0 { 2.0 } else { share };
        let width = column * 0.55;
        let body = egui::Rect::from_min_size(
            egui::pos2(x0 + (column - width) / 2.0, rect.top() + BARS - height),
            vec2(width, height),
        );
        let painter = ui.painter();
        painter.rect_filled(
            body,
            CornerRadius::same(3),
            if bar.today { gold(dark) } else { others },
        );
        painter.text(
            egui::pos2(slot.center().x, rect.bottom()),
            egui::Align2::CENTER_BOTTOM,
            bar.label,
            FontId::proportional(10.0),
            if bar.today { text } else { weak },
        );
        let id = ui.id().with(("bar", i));
        ui.interact(slot, id, Sense::hover())
            .on_hover_text(hover_label(bar));
    }
}

/// The list: Pause Typing Along, Nap Now, Settings…, Quit Catav.
fn rows(ui: &mut Ui, model: &Model) -> Vec<Action> {
    let mut actions = vec![];
    ui.spacing_mut().item_spacing.y = 0.0;
    let paused = model.prefs.mirroring_paused;
    let (_, asked) = list_row(ui, "Pause Typing Along", true, Some(paused));
    if let Some(on) = asked {
        actions.push(Action::Change(Change::Paused(on)));
    }
    if naps(model)
        && list_row(ui, "Nap Now", model.prefs.cat_visible, None)
            .0
            .clicked()
    {
        actions.push(Action::Nap);
    }
    if list_row(ui, "Settings…", true, None).0.clicked() {
        actions.push(Action::OpenSettings);
    }
    if list_row(ui, "Quit Catav", true, None).0.clicked() {
        actions.push(Action::Quit);
    }
    actions
}

/// A full-width row of the list: its label, and a switch at the right if `switch` is given
/// (its value); the row is a button otherwise. With a switch, the value it asks for.
fn list_row(
    ui: &mut Ui,
    label: &str,
    enabled: bool,
    on: Option<bool>,
) -> (egui::Response, Option<bool>) {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), sense);
    // A switch labels itself.
    if on.is_none() {
        response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    }
    let hovered = enabled && response.hovered();
    let color = if enabled {
        ui.visuals().text_color()
    } else {
        ui.visuals().weak_text_color().gamma_multiply(0.6)
    };
    if hovered {
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            ui.visuals().widgets.hovered.weak_bg_fill,
        );
    }
    ui.painter().text(
        rect.left_center() + vec2(6.0, 0.0),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        color,
    );
    let mut asked = None;
    if let Some(on) = on {
        let mut inner = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect.shrink2(vec2(6.0, 0.0)))
                .layout(Layout::right_to_left(Align::Center)),
        );
        let (_, toggled) = switch(&mut inner, on, label);
        asked = toggled.or_else(|| response.clicked().then_some(!on));
    }
    (response, asked.filter(|_| enabled))
}
