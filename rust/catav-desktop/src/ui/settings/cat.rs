//! Cat (the Mac's `CatSettings`): the person's cat typing "hello there" on its stage, then one
//! group of rows, each its name on the left and its choices on the right: the fur, eyes and
//! keyboard swatches, and the accessory tiles, each a portrait of the cat's head wearing it
//! (drawn once per open for the fur and eyes shown, map G8). The Mac heads the accessories as a
//! section of their own; here they are a row, so the tab fits the window.

use super::{Making, group, group_fill, keyboard};
use crate::ui::pane::{self, CatPane, Look};
use crate::ui::style::{self, GAP, GRID, HALF, ROW};
use crate::ui::{Action, Model};
use catav_draw::color::RGBA;
use catav_draw::theme::{Accessory, CatTheme, EyeColor, FurColor, KeyboardFinish};
use catav_shell::form::Change;
use egui::{
    Align, Color32, ColorImage, Layout, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, WidgetInfo, WidgetType, vec2,
};

/// The demo cat's width, in points: the desktop's Large cat.
pub const DEMO_WIDTH: f64 = 240.0;
/// A swatch's diameter, and an accessory tile's portrait side, in points (the Mac's).
const SWATCH: f32 = 22.0;
const TILE: f32 = 52.0;
/// An accessory's tile: its portrait and its name under it.
const TILE_SIZE: egui::Vec2 = vec2(TILE + 12.0, TILE + 20.0);
/// The accessories' row.
pub const ACCESSORY: &str = "Accessory";

/// The Cat tab's cat and portraits, while the tab is open.
#[derive(Default)]
pub struct CatTab {
    demo: Option<CatPane>,
    /// The look and pop-ups switch the demo cat was last given.
    given: Option<(CatTheme, bool)>,
    portraits: Option<Portraits>,
}

/// The accessory tiles' pictures for one fur and eyes, at one scale.
struct Portraits {
    key: (FurColor, EyeColor, u32, bool),
    tiles: Vec<TextureHandle>,
}

impl CatTab {
    /// The demo cat, while the tab shows.
    pub fn pane(&mut self) -> Option<&mut CatPane> {
        self.demo.as_mut()
    }

    /// The tab closed: its cat goes (the portraits stay for the window's life).
    pub fn leave(&mut self) {
        self.demo = None;
        self.given = None;
    }

    pub fn ui(&mut self, ui: &mut Ui, making: &Making, model: &Model) -> Vec<Action> {
        let mut actions = vec![];
        let theme = model.prefs.theme;
        let popups = model.prefs.show_key_popups;
        let demo = self.demo.get_or_insert_with(|| {
            CatPane::demo(
                making.desktop,
                &model.prefs,
                keyboard(&model.prefs),
                making.fonts.clone(),
                DEMO_WIDTH,
            )
        });
        match self.given {
            Some(given) if given == (theme, popups) => {}
            Some(_) => {
                demo.set_theme(theme);
                demo.set_show_popups(popups);
            }
            None => {}
        }
        self.given = Some((theme, popups));
        demo.give_labels(&model.labels);
        let behind = ui.visuals().panel_fill;
        demo.place(ui, (CatPane::height_for(DEMO_WIDTH) + 16.0) as f32, behind);
        style::gap(ui, GAP);

        let tiles = self.portraits(ui, making, theme);
        let mut pick = |t: CatTheme| {
            if t != theme {
                actions.push(Action::Change(Change::Theme(t)));
            }
        };
        group(ui, |ui| {
            let fur = swatches(
                ui,
                "Fur",
                &FurColor::ALL,
                theme.fur,
                |f| f.display_name(),
                |ui, rect, f| fur_swatch(ui, rect, *f),
            );
            if let Some(fur) = fur {
                pick(CatTheme { fur, ..theme });
            }
            super::divider(ui);
            let eyes = swatches(
                ui,
                "Eyes",
                &EyeColor::ALL,
                theme.eyes,
                |e| e.display_name(),
                |ui, rect, e| {
                    let iris = CatTheme { eyes: *e, ..theme }.palette().iris;
                    dot(ui, rect, colour(iris));
                },
            );
            if let Some(eyes) = eyes {
                pick(CatTheme { eyes, ..theme });
            }
            super::divider(ui);
            let keyboard = swatches(
                ui,
                "Keyboard",
                &KeyboardFinish::ALL,
                theme.keyboard,
                |k| k.display_name(),
                |ui, rect, k| {
                    let body = CatTheme {
                        keyboard: *k,
                        ..theme
                    }
                    .palette()
                    .kb_body;
                    dot(ui, rect, colour(body));
                },
            );
            if let Some(keyboard) = keyboard {
                pick(CatTheme { keyboard, ..theme });
            }
            super::divider(ui);
            ui.horizontal(|ui| {
                // Its height first: the name centred on the tiles.
                ui.set_min_height(TILE_SIZE.y);
                ui.label(ACCESSORY);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    strip(ui, Accessory::ALL.len(), TILE_SIZE, |ui| {
                        for (i, accessory) in Accessory::ALL.into_iter().enumerate() {
                            let on = theme.accessory == accessory;
                            if tile(ui, tiles.get(i), accessory.display_name(), on) && !on {
                                pick(CatTheme { accessory, ..theme });
                            }
                        }
                    });
                });
            });
        });
        actions
    }

    /// The accessory tiles' pictures for `theme`'s fur and eyes at the window's scale: drawn the
    /// first time they're asked for, kept while they stay the same.
    fn portraits(&mut self, ui: &Ui, making: &Making, theme: CatTheme) -> Vec<TextureHandle> {
        let ppp = ui.ctx().pixels_per_point();
        let px = (TILE * ppp).round() as u32;
        let dark = ui.visuals().dark_mode;
        let key = (theme.fur, theme.eyes, px, dark);
        if self.portraits.as_ref().is_none_or(|p| p.key != key) {
            let look = Look {
                dark,
                behind: group_fill(ui),
            };
            let tiles = Accessory::ALL
                .into_iter()
                .filter_map(|accessory| {
                    let theme = CatTheme { accessory, ..theme };
                    let face = pane::portrait(making.desktop, theme, px, making.fonts.clone())?;
                    let picture = pane::on_stage(&face, ppp, look, 10.0)?;
                    let size = [picture.width() as usize, picture.height() as usize];
                    let image = ColorImage::from_rgba_premultiplied(size, picture.data());
                    let name = format!("portrait-{}", accessory.raw_value());
                    Some(ui.ctx().load_texture(name, image, TextureOptions::LINEAR))
                })
                .collect();
            self.portraits = Some(Portraits { key, tiles });
        }
        self.portraits
            .as_ref()
            .map_or_else(Vec::new, |p| p.tiles.clone())
    }
}

/// `n` things of `size` side by side, [`GRID`] apart, left to right (the Tab key's order too),
/// at the right of a right-to-left row.
fn strip(ui: &mut Ui, n: usize, size: egui::Vec2, add: impl FnOnce(&mut Ui)) {
    let n = n as f32;
    let width = n * size.x + (n - 1.0) * GRID;
    ui.allocate_ui_with_layout(
        vec2(width, size.y),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = GRID;
            add(ui);
        },
    );
}

/// A row of swatches: the name, the chosen one's name in grey, then a round swatch for each
/// option, the chosen one ringed. The option clicked, if any.
fn swatches<T: Copy + PartialEq>(
    ui: &mut Ui,
    name: &str,
    options: &[T],
    chosen: T,
    title: impl Fn(&T) -> &'static str,
    draw: impl Fn(&Ui, Rect, &T),
) -> Option<T> {
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.set_min_height(ROW);
        ui.label(name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let size = vec2(SWATCH + 6.0, SWATCH + 6.0);
            strip(ui, options.len(), size, |ui| {
                for option in options {
                    let on = *option == chosen;
                    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
                    let label = title(option);
                    response.widget_info(|| {
                        WidgetInfo::selected(WidgetType::RadioButton, true, on, label)
                    });
                    draw(ui, rect.shrink(3.0), option);
                    let edge = ui
                        .visuals()
                        .widgets
                        .noninteractive
                        .fg_stroke
                        .color
                        .gamma_multiply(0.3);
                    ui.painter()
                        .circle_stroke(rect.center(), SWATCH / 2.0, Stroke::new(1.0, edge));
                    if on {
                        ui.painter().circle_stroke(
                            rect.center(),
                            SWATCH / 2.0 + 2.5,
                            Stroke::new(2.0, style::colours(ui).accent),
                        );
                    }
                    style::focus_ring(ui, &response, rect, rect.width() / 2.0);
                    if response.on_hover_text(label).clicked() {
                        clicked = Some(*option);
                    }
                }
            });
            ui.add_space(HALF);
            ui.label(RichText::new(title(&chosen)).weak());
        });
    });
    clicked
}

/// A round swatch of one colour.
fn dot(ui: &Ui, rect: Rect, colour: Color32) {
    ui.painter()
        .circle_filled(rect.center(), rect.width() / 2.0, colour);
}

/// A fur's swatch: its colour; a calico's with its two patches.
fn fur_swatch(ui: &Ui, rect: Rect, fur: FurColor) {
    let palette = CatTheme {
        fur,
        ..CatTheme::INK
    }
    .palette();
    dot(ui, rect, colour(palette.fur));
    if palette.has_patches {
        let c = rect.center();
        let painter = ui.painter().with_clip_rect(rect);
        painter.circle_filled(c + vec2(-4.0, -4.0), 6.0, colour(palette.patch_a));
        painter.circle_filled(c + vec2(5.0, 4.0), 4.5, colour(palette.patch_b));
    }
}

/// An accessory's tile: its portrait on the stage, ringed when chosen, its name under it.
/// Whether it was clicked.
fn tile(ui: &mut Ui, picture: Option<&TextureHandle>, name: &str, on: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(TILE_SIZE, Sense::click());
    response.widget_info(|| WidgetInfo::selected(WidgetType::RadioButton, true, on, name));
    let face = Rect::from_center_size(
        egui::pos2(rect.center().x, rect.top() + TILE / 2.0),
        vec2(TILE, TILE),
    );
    if let Some(picture) = picture {
        ui.painter().image(
            picture.id(),
            face,
            Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    let stroke = if on {
        Stroke::new(2.0, style::colours(ui).accent)
    } else {
        Stroke::new(
            0.5,
            ui.visuals()
                .widgets
                .noninteractive
                .fg_stroke
                .color
                .gamma_multiply(0.25),
        )
    };
    ui.painter()
        .rect_stroke(face, 10.0, stroke, StrokeKind::Inside);
    style::focus_ring(ui, &response, rect, 10.0);
    let text = if on {
        RichText::new(name).small()
    } else {
        RichText::new(name).small().weak()
    };
    let galley = ui.painter().layout_no_wrap(
        text.text().to_string(),
        egui::TextStyle::Small.resolve(ui.style()),
        if on {
            ui.visuals().strong_text_color()
        } else {
            ui.visuals().weak_text_color()
        },
    );
    let at = egui::pos2(rect.center().x - galley.size().x / 2.0, face.bottom() + 4.0);
    ui.painter().galley(at, galley, Color32::PLACEHOLDER);
    response.clicked()
}

/// A palette colour for egui (opaque sRGB as the cat draws it).
fn colour(c: RGBA) -> Color32 {
    let byte = |v: f64| (v * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(byte(c.r), byte(c.g), byte(c.b), byte(c.a))
}
