//! Behavior (the Mac's `BehaviorSettings`): one section per feature, generated from the core's
//! catalog (`Desktop::sections`, in its Settings order) with no code per feature:
//! 1. the title and summary, a ▶ for its scenes and its switch;
//! 2. the preview's stage while open (one at a time, closed with the tab): a cat playing the
//!    scene (`CatPane`), the scene picker, ↻ and ✕, the scene's "when";
//! 3. its options while it is on, each shown only while its condition holds (`shows`), its
//!    control by kind: a checkbox, a combo (with "Custom (%g)" for a value the choices don't
//!    list), a slider, hour and minute, or the place (Night eyes: estimated from the time zone;
//!    "Use My Location" is the Mac's only), then its footnote.
//!
//! A feature this computer can't serve is greyed out: its switch disabled (a stored switch is
//! kept in the file, `form`), no ▶, no options; [`UNAVAILABLE`] under it at full contrast.

use super::{Making, caption, divider, group, group_fill, keyboard, row, switch};
use crate::ui::pane::CatPane;
use crate::ui::style::{self, CONTROL, GAP, GRID, HALF};
use crate::ui::{Action, Model};
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::{
    ModuleSettings, SettingKind, SettingSpec, SettingValue,
};
use catav_draw::theme::CatTheme;
use catav_shell::form::{Change, PreviewRef, Section, UNAVAILABLE};
use egui::{Align, Layout, Response, RichText, Sense, Stroke, Ui, WidgetInfo, WidgetType, vec2};

/// The preview cat's width, in points: the desktop's Large cat (the Mac's stage is 320 pt; at
/// the Large size a playing preview costs about what the cat typing does).
pub const STAGE_WIDTH: f64 = 240.0;

/// The tab's open preview, if any.
#[derive(Default)]
pub struct BehaviorTab {
    stage: Option<Stage>,
}

/// A feature's preview, open in its section.
struct Stage {
    module: ModuleID,
    /// The scene; `None`: the feature's first.
    scene: Option<&'static str>,
    /// The scene's cat; `None` if the core can't play it (the stage shows empty).
    pane: Option<CatPane>,
    /// Whether the pane was made for the scene (anew after ↻ or another scene).
    made: bool,
    /// The options and look its cat was last given.
    given: Option<(ModuleSettings, CatTheme)>,
    /// Bring the stage into view at its next layout.
    scroll: bool,
}

/// What the person did to a section's preview.
enum StageAsk {
    Open,
    Close,
    Replay,
    Scene(&'static str),
}

impl BehaviorTab {
    /// Opens `module`'s preview at `scene` (its first if `None`), closing any other.
    pub fn open(&mut self, module: ModuleID, scene: Option<&'static str>) {
        self.stage = Some(Stage {
            module,
            scene,
            pane: None,
            made: false,
            given: None,
            scroll: true,
        });
    }

    /// The tab closed: its preview goes.
    pub fn leave(&mut self) {
        self.stage = None;
    }

    /// The preview's cat, while one plays.
    pub fn pane(&mut self) -> Option<&mut CatPane> {
        self.stage.as_mut()?.pane.as_mut()
    }

    pub fn ui(&mut self, ui: &mut Ui, making: &Making, model: &Model) -> Vec<Action> {
        let mut actions = vec![];
        let mut asked = None;
        egui::ScrollArea::vertical()
            .auto_shrink(false)
            .show(ui, |ui| {
                for (i, section) in model.sections.iter().enumerate() {
                    if i > 0 {
                        style::gap(ui, GAP);
                    }
                    if let Some(ask) = self.section(ui, making, model, section, &mut actions) {
                        asked = Some((section.id, ask));
                    }
                }
                style::follow_focus(ui);
            });
        match asked {
            Some((id, StageAsk::Open)) => self.open(id, None),
            Some((_, StageAsk::Close)) => self.stage = None,
            Some((id, StageAsk::Replay)) => {
                let scene = self.stage.as_ref().and_then(|s| s.scene);
                self.open(id, scene);
            }
            Some((id, StageAsk::Scene(scene))) => self.open(id, Some(scene)),
            None => {}
        }
        if asked.is_some() {
            // The new stage's cat is made at the next pass.
            ui.ctx().request_repaint();
        }
        actions
    }

    /// One feature's section; what the person did to its preview.
    fn section(
        &mut self,
        ui: &mut Ui,
        making: &Making,
        model: &Model,
        section: &Section,
        actions: &mut Vec<Action>,
    ) -> Option<StageAsk> {
        let open = self.stage.as_ref().is_some_and(|s| s.module == section.id);
        let mut asked = None;
        group(ui, |ui| {
            ui.add_enabled_ui(section.available, |ui| {
                // The title, its ▶ and its switch on one line (the Mac's), the summary under it.
                ui.horizontal(|ui| {
                    ui.set_min_height(CONTROL);
                    let title = ui.label(RichText::new(section.title).strong()).id;
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (response, on) = switch(ui, section.on, section.title);
                        let _ = response.labelled_by(title);
                        if let Some(on) = on {
                            actions.push(Action::Change(Change::Module { id: section.id, on }));
                        }
                        if section.available && !section.previews.is_empty() {
                            let label = if open {
                                "Close preview".to_string()
                            } else {
                                format!("Preview {}", section.title)
                            };
                            if icon(ui, if open { Icon::Stop } else { Icon::Play }, &label)
                                .clicked()
                            {
                                asked = Some(if open {
                                    StageAsk::Close
                                } else {
                                    StageAsk::Open
                                });
                            }
                        }
                    });
                });
                caption(ui, section.summary);
                if open && let Some(stage) = &mut self.stage {
                    asked = stage.ui(ui, making, model, section).or(asked.take());
                }
                if section.on {
                    for spec in &section.specs {
                        if model.modules.shows(spec, &section.specs) {
                            divider(ui);
                            control(ui, model, spec, actions);
                        }
                    }
                }
            });
            // Under the summary (an unavailable feature has no ▶ and no options), outside the
            // disabled scope, which egui draws at half opacity: the secondary text's full
            // contrast.
            if !section.available {
                caption(ui, UNAVAILABLE);
            }
        });
        asked
    }
}

impl Stage {
    /// The stage in `section`: the scene's cat (made at its first layout, given the person's
    /// options and look as they change), the scene picker, ↻ and ✕, the scene's "when".
    fn ui(
        &mut self,
        ui: &mut Ui,
        making: &Making,
        model: &Model,
        section: &Section,
    ) -> Option<StageAsk> {
        let previews = &section.previews;
        let scene = self
            .scene
            .and_then(|id| previews.iter().find(|p| p.id == id))
            .or(previews.first())?;
        self.scene = Some(scene.id);
        let given = (model.modules.clone(), model.prefs.theme);
        if !self.made {
            self.pane = CatPane::preview(
                making.desktop,
                section.id,
                scene.id,
                model.modules.clone(),
                model.prefs.theme,
                keyboard(&model.prefs),
                making.fonts.clone(),
                STAGE_WIDTH,
            );
            self.made = true;
        } else if let (Some(pane), Some((options, theme))) = (&mut self.pane, &self.given) {
            if *options != given.0 {
                pane.set_options(given.0.clone());
            }
            if *theme != given.1 {
                pane.set_theme(given.1);
            }
        }
        self.given = Some(given);
        if let Some(pane) = &mut self.pane {
            pane.give_labels(&model.labels);
        }
        style::gap(ui, GRID);
        let height = (CatPane::height_for(STAGE_WIDTH) + 16.0) as f32;
        let response = match &mut self.pane {
            Some(pane) => pane.place(ui, height, group_fill(ui)),
            None => {
                ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover())
                    .1
            }
        };
        if std::mem::take(&mut self.scroll) {
            response.scroll_to_me(Some(Align::Center));
        }
        let mut asked = None;
        ui.horizontal(|ui| {
            if let Some(id) = scene_picker(ui, section, scene) {
                asked = Some(StageAsk::Scene(id));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon(ui, Icon::Close, "Close preview").clicked() {
                    asked = Some(StageAsk::Close);
                }
                if icon(ui, Icon::Replay, "Replay").clicked() {
                    asked = Some(StageAsk::Replay);
                }
            });
        });
        caption(ui, scene.when);
        asked
    }
}

/// The scene picker (the Mac's): one scene, its title; two to four, a segmented choice; more, a
/// combo. The scene picked, if another.
fn scene_picker(ui: &mut Ui, section: &Section, scene: &PreviewRef) -> Option<&'static str> {
    let previews = &section.previews;
    let mut picked = None;
    match previews.len() {
        0 | 1 => {
            ui.label(RichText::new(scene.title).strong());
        }
        2..=4 => {
            let titles: Vec<&str> = previews.iter().map(|p| p.title).collect();
            let at = previews.iter().position(|p| p.id == scene.id).unwrap_or(0);
            picked = style::segmented(ui, &titles, at, None).map(|i| previews[i].id);
        }
        _ => {
            egui::ComboBox::from_id_salt(("scene", section.id.name()))
                .selected_text(scene.title)
                .show_ui(ui, |ui| {
                    for p in previews {
                        if ui.selectable_label(p.id == scene.id, p.title).clicked()
                            && p.id != scene.id
                        {
                            picked = Some(p.id);
                        }
                    }
                });
        }
    }
    picked
}

/// An option's control, by its kind, then its footnote.
fn control(ui: &mut Ui, model: &Model, spec: &SettingSpec, actions: &mut Vec<Action>) {
    let (module, name) = (spec.module, spec.name);
    let value = model.modules.get_spec(spec);
    let mut set = |value: SettingValue| {
        actions.push(Action::Change(Change::Spec {
            module,
            name,
            value,
        }));
    };
    match &spec.kind {
        SettingKind::Toggle => row(ui, spec.title, |ui, label| {
            let on = value == SettingValue::Bool(true);
            let (response, asked) = switch(ui, on, spec.title);
            let _ = response.labelled_by(label);
            if let Some(on) = asked {
                set(SettingValue::Bool(on));
            }
        }),
        SettingKind::Choice(choices) => row(ui, spec.title, |ui, label| {
            let n = number(value);
            let text = choices.iter().find(|(_, v)| *v == n).map_or_else(
                || format!("Custom ({})", format_g(n)),
                |(l, _)| l.to_string(),
            );
            let combo = egui::ComboBox::from_id_salt(&spec.storage_key)
                .selected_text(text)
                .show_ui(ui, |ui| {
                    for (title, v) in choices {
                        if ui.selectable_label(*v == n, *title).clicked() && *v != n {
                            set(SettingValue::Number(*v));
                        }
                    }
                });
            let _ = combo.response.labelled_by(label);
        }),
        SettingKind::Slider(range) => row(ui, spec.title, |ui, label| {
            let mut v = number(value);
            let slider = egui::Slider::new(&mut v, range.clone()).show_value(false);
            if ui.add(slider).labelled_by(label).changed() {
                set(SettingValue::Number(v));
            }
        }),
        SettingKind::TimeOfDay => row(ui, spec.title, |ui, label| {
            // Minutes from midnight.
            let minutes = (number(value).round() as i64).rem_euclid(24 * 60);
            let (mut hour, mut minute) = (minutes / 60, minutes % 60);
            let two = |v: f64, _: std::ops::RangeInclusive<usize>| format!("{:02}", v as i64);
            ui.spacing_mut().item_spacing.x = HALF;
            let m = ui.add(
                egui::DragValue::new(&mut minute)
                    .range(0..=59)
                    .custom_formatter(two),
            );
            ui.label(":");
            let h = ui
                .add(
                    egui::DragValue::new(&mut hour)
                        .range(0..=23)
                        .custom_formatter(two),
                )
                .labelled_by(label);
            if m.changed() || h.changed() {
                set(SettingValue::Number((hour * 60 + minute) as f64));
            }
        }),
        SettingKind::Location {
            latitude,
            longitude,
        } => {
            let located = value == SettingValue::Bool(true);
            let place = if located {
                let (lat, lon) = (model.modules.get(*latitude), model.modules.get(*longitude));
                format!(
                    "{:.1}°{}, {:.1}°{}",
                    lat.abs(),
                    if lat >= 0.0 { "N" } else { "S" },
                    lon.abs(),
                    if lon >= 0.0 { "E" } else { "W" }
                )
            } else {
                match model.zone.as_deref().and_then(city) {
                    Some(city) => format!("Estimated from your time zone ({city})"),
                    None => "Estimated from your time zone".to_string(),
                }
            };
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(spec.title);
                    ui.label(RichText::new(place).small().weak());
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add_enabled(located, egui::Button::new("Clear"))
                        .clicked()
                    {
                        actions.push(Action::Change(Change::ClearLocation { module }));
                    }
                });
            });
        }
    }
    if let Some(note) = spec.footnote {
        caption(ui, note);
    }
}

/// A number option's value (0 for a switch, which a number option never is).
fn number(value: SettingValue) -> f64 {
    match value {
        SettingValue::Number(n) => n,
        SettingValue::Bool(_) => 0.0,
    }
}

/// The city of a zone id (`America/New_York` → "New York"), as the Mac's `LocationRow` says it.
pub fn city(zone: &str) -> Option<String> {
    let last = zone.rsplit('/').next().filter(|c| !c.is_empty())?;
    Some(last.replace('_', " "))
}

/// `v` as C's `%g` writes it (Swift's `String(format: "%g")`): six significant digits, no
/// trailing zeros, an exponent below 1e-4 or from 1e6.
pub fn format_g(v: f64) -> String {
    if !v.is_finite() {
        return format!("{v}");
    }
    if v == 0.0 {
        return "0".to_string();
    }
    let trim = |s: String| {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    };
    // The exponent after rounding to six digits.
    let sci = format!("{v:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", trim(mantissa.to_string()), exp.abs())
    } else {
        let decimals = (5 - exp).max(0) as usize;
        trim(format!("{v:.decimals$}"))
    }
}

/// The small round buttons' pictures.
#[derive(Clone, Copy)]
enum Icon {
    Play,
    Stop,
    Replay,
    Close,
}

/// A small round button with `icon`, a control's height, `label` for screen readers and the
/// tests.
fn icon(ui: &mut Ui, icon: Icon, label: &str) -> Response {
    let side = CONTROL;
    let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    style::focus_ring(ui, &response, rect, 0.5 * side);
    let colour = ui.style().interact(&response).fg_stroke.color;
    let stroke = Stroke::new(1.4, colour);
    let painter = ui.painter();
    let c = rect.center();
    let r = side * 0.42;
    match icon {
        Icon::Play | Icon::Stop => {
            painter.circle_stroke(c, r, stroke);
            if let Icon::Play = icon {
                let points = vec![
                    c + vec2(-0.32 * r, -0.48 * r),
                    c + vec2(0.52 * r, 0.0),
                    c + vec2(-0.32 * r, 0.48 * r),
                ];
                painter.add(egui::Shape::convex_polygon(points, colour, Stroke::NONE));
            } else {
                let s = 0.38 * r;
                let square = egui::Rect::from_center_size(c, vec2(2.0 * s, 2.0 * s));
                painter.rect_filled(square, 1.0, colour);
            }
        }
        Icon::Replay => {
            // Most of a circle, open at the top right, its end an arrowhead.
            let r = 0.62 * r;
            let at = |a: f32| c + r * vec2(a.cos(), a.sin());
            let (from, to) = (-0.35f32, 4.4f32);
            let points: Vec<_> = (0..=24)
                .map(|i| at(from + (to - from) * i as f32 / 24.0))
                .collect();
            painter.add(egui::Shape::line(points, stroke));
            let tip = at(from);
            let head = vec![
                tip + vec2(-0.55 * r, -0.05 * r),
                tip + vec2(0.25 * r, -0.55 * r),
                tip + vec2(0.30 * r, 0.30 * r),
            ];
            painter.add(egui::Shape::convex_polygon(head, colour, Stroke::NONE));
        }
        Icon::Close => {
            let s = 0.32 * r * 1.4;
            painter.line_segment([c + vec2(-s, -s), c + vec2(s, s)], stroke);
            painter.line_segment([c + vec2(-s, s), c + vec2(s, -s)], stroke);
        }
    }
    response
}
