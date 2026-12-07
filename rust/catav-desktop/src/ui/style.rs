//! The windows' look in one place: the type scale, the spacing on an 8-pt grid, and the colours
//! of both themes, chosen for contrast (WCAG 2): text at least 4.5:1 on every fill it sits on,
//! the marks and controls that carry a state (a switch's track, the focus ring, a chosen
//! segment, the week's bars) at least 3:1. [`install`] gives a window's egui context both themes.

use egui::{
    Color32, CornerRadius, FontFamily, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind,
    Style, TextStyle, Theme, Ui, WidgetInfo, WidgetType, vec2,
};

/// The type scale, in points: four sizes, every text in the windows one of them. egui's own
/// styles map onto it ([`install`]): Small is a caption, Body and Button the body, Heading the
/// display size.
pub const CAPTION: f32 = 11.0;
pub const BODY: f32 = 13.0;
pub const TITLE: f32 = 15.0;
pub const DISPLAY: f32 = 22.0;
/// Every size of the scale, smallest first.
pub const TYPE_SCALE: [f32; 4] = [CAPTION, BODY, TITLE, DISPLAY];

/// The 8-pt grid: the spaces between things are multiples of [`GRID`], with [`HALF`] steps
/// inside a control and between the lines of a block of text.
pub const GRID: f32 = 8.0;
pub const HALF: f32 = 4.0;
/// A window's edge to its content, and a group's sides to its rows.
pub const MARGIN: f32 = 16.0;
/// Between two groups, and from a group to the caption under it.
pub const GAP: f32 = 16.0;
/// Above a heading (to the group before it).
pub const SECTION: f32 = 24.0;
/// A row of a group (a label and its control), and the stats window's rows.
pub const ROW: f32 = 32.0;
/// A control's height: a button, a segmented picker, a combo.
pub const CONTROL: f32 = 24.0;
/// A switch's size, and its knob's inset from the track's edge.
pub const SWITCH: (f32, f32) = (36.0, 20.0);
const KNOB_INSET: f32 = 2.0;
/// The corners of a group, and of a control.
pub const GROUP_RADIUS: u8 = 8;
pub const CONTROL_RADIUS: u8 = 6;
/// The focus ring: its width, and its gap from the control's edge.
pub const RING: f32 = 2.0;
const RING_GAP: f32 = 1.0;

/// The colours of one theme.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Palette {
    /// The window behind everything.
    pub window: Color32,
    /// A group's (and a card's or a tile's) fill.
    pub group: Color32,
    /// Text.
    pub ink: Color32,
    /// Secondary text: captions, summaries, footnotes.
    pub secondary: Color32,
    /// A group's edge and the lines between rows (decoration: no state rests on it).
    pub border: Color32,
    /// The primary button, a switch that is on, the chosen segment, the ring of a chosen swatch
    /// or accessory.
    pub accent: Color32,
    /// Text and a switch's knob on the accent.
    pub on_accent: Color32,
    /// A switch's track when it is off.
    pub control: Color32,
    /// The ring round the control that has the keyboard focus.
    pub focus: Color32,
    /// A note that something went wrong (a shortcut another app has, a change that failed).
    pub warning: Color32,
    /// The fill of a button that erases (white text on it).
    pub danger: Color32,
    /// Gold marks: today's bar, the first-run window's bullets.
    pub gold: Color32,
    /// The other days' bars.
    pub bar: Color32,
}

/// The colours of the dark theme, or the light one. The ratios each pair reaches are
/// `tests/ui_style.rs`'s (light / dark): text 14.3 / 12.9:1 on the window, secondary text
/// 4.8 / 6.2:1 on the window and 5.1 / 5.4:1 on a group, white on the accent 6.3 / 4.9:1;
/// today's bar 3.4 / 11.8:1, the other bars 3.2 / 3.1:1, a switch on 6.3 / 3.1:1 and off
/// 3.3 / 3.1:1, the focus ring 5.9 / 7.2:1.
pub fn palette(dark: bool) -> Palette {
    if dark {
        Palette {
            window: Color32::from_gray(27),
            group: Color32::from_gray(38),
            ink: Color32::from_gray(223),
            secondary: Color32::from_gray(155),
            border: Color32::from_gray(60),
            accent: Color32::from_rgb(0, 112, 210),
            on_accent: Color32::WHITE,
            control: Color32::from_gray(112),
            focus: Color32::from_rgb(100, 170, 255),
            warning: Color32::from_rgb(255, 105, 97),
            danger: Color32::from_rgb(196, 40, 40),
            gold: Color32::from_rgb(0xE9, 0xD8, 0x5A),
            bar: Color32::from_gray(104),
        }
    } else {
        Palette {
            window: Color32::from_gray(248),
            group: Color32::from_gray(255),
            ink: Color32::from_gray(38),
            secondary: Color32::from_gray(110),
            border: Color32::from_gray(190),
            accent: Color32::from_rgb(0, 95, 184),
            on_accent: Color32::WHITE,
            control: Color32::from_gray(142),
            focus: Color32::from_rgb(0, 95, 184),
            warning: Color32::from_rgb(196, 40, 40),
            danger: Color32::from_rgb(196, 40, 40),
            // The Mac's #E0A800 reads at 2.0:1 on the window: a deeper gold.
            gold: Color32::from_rgb(0xB0, 0x7F, 0x00),
            bar: Color32::from_gray(140),
        }
    }
}

/// The palette of the theme `ui` shows.
pub fn colours(ui: &Ui) -> Palette {
    palette(ui.visuals().dark_mode)
}

/// Gives `ctx` the windows' look in both themes: the type scale, the spacing and the colours.
pub fn install(ctx: &egui::Context) {
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |style| apply(style, theme == Theme::Dark));
    }
}

fn apply(style: &mut Style, dark: bool) {
    let p = palette(dark);
    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(CAPTION, FontFamily::Proportional),
        ),
        (TextStyle::Body, FontId::new(BODY, FontFamily::Proportional)),
        (
            TextStyle::Button,
            FontId::new(BODY, FontFamily::Proportional),
        ),
        (
            TextStyle::Heading,
            FontId::new(DISPLAY, FontFamily::Proportional),
        ),
        (
            TextStyle::Monospace,
            FontId::new(BODY, FontFamily::Monospace),
        ),
    ]
    .into();
    let spacing = &mut style.spacing;
    spacing.item_spacing = vec2(GRID, HALF);
    spacing.button_padding = vec2(12.0, 2.0);
    spacing.interact_size.y = CONTROL;
    let v = &mut style.visuals;
    v.panel_fill = p.window;
    v.window_fill = p.window;
    v.weak_text_color = Some(p.secondary);
    v.warn_fg_color = p.warning;
    // A chosen item in a combo's list: the focus blue on a pale (light) or deep (dark) blue.
    v.selection.bg_fill = if dark {
        Color32::from_rgb(0, 60, 100)
    } else {
        Color32::from_rgb(204, 228, 255)
    };
    v.selection.stroke = Stroke::new(1.0, p.focus);
    let w = &mut v.widgets;
    w.noninteractive.fg_stroke.color = p.ink;
    w.noninteractive.bg_stroke.color = p.border;
    w.noninteractive.bg_fill = p.window;
    w.noninteractive.weak_bg_fill = p.window;
    w.inactive.fg_stroke.color = p.ink;
    // egui draws a control that has the keyboard focus (or is pressed) with its active look:
    // the focus ring.
    w.active.bg_stroke = Stroke::new(RING, p.focus);
    for look in [&mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
        look.corner_radius = CornerRadius::same(CONTROL_RADIUS);
    }
}

/// Moves on so the next thing sits `space` below the last (egui's item spacing included).
pub fn gap(ui: &mut Ui, space: f32) {
    ui.add_space(space - ui.spacing().item_spacing.y);
}

/// At the end of a scroll area's content: brings the control that has just taken the keyboard
/// focus into view (egui doesn't), at once, centred; one already in view (a time field clicked)
/// stays where it is.
pub fn follow_focus(ui: &Ui) {
    let ctx = ui.ctx();
    let Some(focused) = ctx
        .memory(|m| m.focused())
        .and_then(|id| ctx.read_response(id))
        .filter(Response::gained_focus)
        .filter(|r| !ui.clip_rect().contains_rect(r.rect))
    else {
        return;
    };
    ui.scroll_to_rect_animation(
        focused.rect,
        Some(egui::Align::Center),
        egui::style::ScrollAnimation::none(),
    );
}

/// The focus ring round `rect` (a control's, `radius` its corners) while `response` has the
/// keyboard focus: the controls the windows draw themselves (egui's own show it through their
/// active look, [`install`]).
pub fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: f32) {
    if response.has_focus() {
        let stroke = Stroke::new(RING, colours(ui).focus);
        ui.painter().rect_stroke(
            rect.expand(RING_GAP),
            radius + RING_GAP,
            stroke,
            StrokeKind::Outside,
        );
    }
}

/// A button filled with `fill` (the accent, or the erase button's red), its words in white, at
/// least `min` in size. Focused, its ring goes round the outside: inside, egui's would sit on
/// the fill.
pub fn filled_button(ui: &mut Ui, text: &str, fill: Color32, min: egui::Vec2) -> Response {
    let p = colours(ui);
    let button = egui::Button::new(egui::RichText::new(text).color(p.on_accent))
        .fill(fill)
        .stroke(Stroke::NONE)
        .min_size(min);
    let response = ui.add(button);
    focus_ring(ui, &response, response.rect, f32::from(CONTROL_RADIUS));
    response
}

/// A switch (the Mac's `.toggleStyle(.switch)`), `label` for screen readers and the tests: the
/// accent with a white knob at the right when on, grey with the knob at the left when off.
/// Clicked, the value it asks for.
pub fn switch(ui: &mut Ui, on: bool, label: &str) -> (Response, Option<bool>) {
    let (rect, response) = ui.allocate_exact_size(vec2(SWITCH.0, SWITCH.1), Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, enabled, on, label));
    let asked = response.clicked().then_some(!on);
    if ui.is_rect_visible(rect) {
        let p = colours(ui);
        let how = ui.ctx().animate_bool_responsive(response.id, on);
        let radius = 0.5 * rect.height();
        let track = p.control.lerp_to_gamma(p.accent, how);
        ui.painter().rect_filled(rect, radius, track);
        let knob = radius - KNOB_INSET;
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), how);
        ui.painter()
            .circle_filled(egui::pos2(x, rect.center().y), knob, p.on_accent);
        focus_ring(ui, &response, rect, radius);
    }
    (response, asked)
}

/// One of a few, side by side in one rounded box (the Mac's segmented picker), the chosen one
/// filled with the accent. Each segment is a button, selected when chosen (screen readers, the
/// tests), and labelled by `label` if given. The segment clicked, if not the chosen one.
pub fn segmented(ui: &mut Ui, titles: &[&str], chosen: usize, label: Option<Id>) -> Option<usize> {
    let font = TextStyle::Button.resolve(ui.style());
    let galleys: Vec<_> = titles
        .iter()
        .map(|t| {
            ui.painter()
                .layout_no_wrap(t.to_string(), font.clone(), Color32::PLACEHOLDER)
        })
        .collect();
    let pad = ui.spacing().button_padding.x;
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + 2.0 * pad).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum(), CONTROL), Sense::hover());
    let p = colours(ui);
    let enabled = ui.is_enabled();
    let radius = f32::from(CONTROL_RADIUS);
    ui.painter()
        .rect_stroke(rect, radius, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let mut picked = None;
    let mut x = rect.left();
    for (i, (galley, width)) in galleys.into_iter().zip(widths).enumerate() {
        let segment = Rect::from_min_size(egui::pos2(x, rect.top()), vec2(width, CONTROL));
        x += width;
        let on = i == chosen;
        let id = ui.id().with(("segment", titles, i));
        let mut response = ui.interact(segment, id, Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(WidgetType::SelectableLabel, enabled, on, titles[i])
        });
        if let Some(label) = label {
            response = response.labelled_by(label);
        }
        let inside = segment.shrink(2.0);
        if on {
            ui.painter().rect_filled(inside, radius - 2.0, p.accent);
        } else if response.hovered() {
            let hover = ui.visuals().widgets.hovered.weak_bg_fill;
            ui.painter().rect_filled(inside, radius - 2.0, hover);
        }
        let ink = if on { p.on_accent } else { p.ink };
        let at = segment.center() - 0.5 * galley.size();
        ui.painter().galley(at, galley, ink);
        focus_ring(ui, &response, segment, radius);
        if response.clicked() && !on {
            picked = Some(i);
        }
    }
    picked
}
