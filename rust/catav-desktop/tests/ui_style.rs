//! The windows' look (`ui::style`, the design pass): contrast measured from the themes' colours
//! (WCAG 2: text at least 4.5:1 on every fill it sits on, the marks and controls that carry a
//! state at least 3:1), one type scale, spacing on the 8-pt grid, and a visible focus ring on
//! every control the Tab key reaches, painted through the app's own raster.

use catav_core::math::{max, min};
use catav_desktop::autostart::LoginItem;
use catav_desktop::keys::KeyboardAccess;
use catav_desktop::secure::Detection;
use catav_desktop::ui::painter::Painter;
use catav_desktop::ui::settings::{SettingsView, Tab};
use catav_desktop::ui::stats::StatsView;
use catav_desktop::ui::style::{self, Palette, TYPE_SCALE, palette};
use catav_desktop::ui::welcome::{Step, WelcomeView};
use catav_desktop::ui::{Model, StatsData, System, View, fonts};
use catav_draw::fonts::BundledFonts;
use catav_draw::raster::Fonts;
use catav_shell::app::Desktop;
use catav_shell::form::UNAVAILABLE;
use catav_shell::prefs::AppPrefs;
use egui::{Color32, Event, Key, Modifiers, Pos2, RawInput, Rect, Shape, ViewportId, vec2};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// WCAG 2's relative luminance of an opaque sRGB colour.
fn luminance(c: Color32) -> f64 {
    let lin = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// `c` (premultiplied, maybe translucent) as it shows over the opaque `behind`.
fn over(c: Color32, behind: Color32) -> Color32 {
    let a = f64::from(c.a()) / 255.0;
    let mix = |f: u8, b: u8| (f64::from(f) + f64::from(b) * (1.0 - a)).round() as u8;
    Color32::from_rgb(
        mix(c.r(), behind.r()),
        mix(c.g(), behind.g()),
        mix(c.b(), behind.b()),
    )
}

/// The contrast ratio of `fg` shown over `bg`.
fn contrast(fg: Color32, bg: Color32) -> f64 {
    let (a, b) = (luminance(over(fg, bg)), luminance(bg));
    (max(a, b) + 0.05) / (min(a, b) + 0.05)
}

fn themes() -> [(bool, &'static str, Palette); 2] {
    [
        (false, "light", palette(false)),
        (true, "dark", palette(true)),
    ]
}

/// The style a window's context has in `theme`.
fn installed(theme: egui::Theme) -> egui::Style {
    let ctx = egui::Context::default();
    style::install(&ctx);
    ctx.set_theme(theme);
    (*ctx.global_style()).clone()
}

/// Body text, secondary text, a warning and the words on the accent and on a button read at
/// 4.5:1 or more on every fill they sit on, in both themes; and the windows' egui context uses
/// these colours. "Not available on this system" too, as Behavior draws it (not inside its
/// section's disabled scope, which egui fades to half).
#[test]
fn text_reads_at_4_5_to_1() {
    let mut low = vec![];
    for (dark, name, p) in themes() {
        let theme = if dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        let s = installed(theme);
        let v = &s.visuals;
        assert_eq!(v.panel_fill, p.window, "{name}: the window's fill");
        assert_eq!(v.text_color(), p.ink, "{name}: the text colour");
        assert_eq!(v.weak_text_color(), p.secondary, "{name}: secondary text");
        let pairs = [
            ("text on the window", p.ink, p.window),
            ("text on a group", p.ink, p.group),
            ("secondary text on the window", p.secondary, p.window),
            ("secondary text on a group", p.secondary, p.group),
            ("a warning on the window", p.warning, p.window),
            ("a warning on a group", p.warning, p.group),
            ("words on the accent", p.on_accent, p.accent),
            ("words on the erase button", p.on_accent, p.danger),
            (
                "a button's words",
                v.widgets.inactive.fg_stroke.color,
                v.widgets.inactive.weak_bg_fill,
            ),
            (
                "a chosen list item's words",
                v.selection.stroke.color,
                v.selection.bg_fill,
            ),
        ];
        // Drawn, not chosen: "Not available on this system" as the Behavior tab hands it to the
        // raster (a disabled scope halves what's in it), on its group.
        let unavailable = unavailable_ink(dark);
        assert_eq!(
            unavailable.len(),
            3,
            "{name}: the unavailable features' lines"
        );
        let drawn = unavailable
            .into_iter()
            .map(|ink| ("\"Not available on this system\" on a group", ink, p.group));
        for (what, fg, bg) in pairs.into_iter().chain(drawn) {
            let ratio = contrast(fg, bg);
            println!("{name}: {what}: {ratio:.2}:1");
            if ratio < 4.5 {
                low.push(format!("{name}: {what} {ratio:.2}:1"));
            }
        }
    }
    assert!(low.is_empty(), "below 4.5:1: {low:#?}");
}

/// The colours "Not available on this system" is drawn in on the Behavior tab, one a line (a
/// feature this computer can't serve), as egui hands them to the raster: its glyphs' colour
/// times the opacity of the scope it is in.
fn unavailable_ink(dark: bool) -> Vec<Color32> {
    fn walk(shape: &Shape, inks: &mut Vec<Color32>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, inks)),
            Shape::Text(t) if t.galley.text() == UNAVAILABLE => {
                for section in &t.galley.job.sections {
                    let ink = match (t.override_text_color, section.format.color) {
                        (Some(ink), _) => ink,
                        (None, Color32::PLACEHOLDER) => t.fallback_color,
                        (None, ink) => ink,
                    };
                    // As epaint's tessellator applies it.
                    let faded = t.opacity_factor < 1.0;
                    inks.push(if faded {
                        ink.gamma_multiply(t.opacity_factor)
                    } else {
                        ink
                    });
                }
            }
            _ => {}
        }
    }
    let m = model(dark);
    let ctx = egui::Context::default();
    ctx.set_fonts(fonts::definitions(None));
    style::install(&ctx);
    ctx.set_theme(m.theme);
    let mut view = SettingsView::new(Desktop::new(), cat_fonts(), "0.1.0")
        .with_login(Box::new(Login))
        .on(Tab::Behavior);
    // Tall enough for every section to show: egui doesn't paint what is scrolled out of sight.
    let size = (view.size().0, 4000.0);
    let mut inks = vec![];
    // The second pass, once egui has settled the layout.
    for _ in 0..2 {
        inks.clear();
        let out = ctx.run_ui(input(size, 0), |ui| {
            view.ui(ui, &m);
        });
        for clipped in &out.shapes {
            walk(&clipped.shape, &mut inks);
        }
    }
    inks
}

/// The marks and controls that carry a state stand out at 3:1 or more from what's behind them:
/// today's gold bar and the other days' bars, the first-run bullets, a switch on and off, the
/// chosen segment or swatch, and the focus ring.
#[test]
fn marks_stand_out_at_3_to_1() {
    let mut low = vec![];
    for (_, name, p) in themes() {
        let pairs = [
            ("today's bar", p.gold, p.window),
            ("a bullet in a group", p.gold, p.group),
            ("another day's bar", p.bar, p.window),
            ("a switch that is on", p.accent, p.group),
            ("a switch that is off", p.control, p.group),
            ("a switch's knob, off", p.on_accent, p.control),
            ("the chosen segment or ring", p.accent, p.window),
            ("the focus ring on the window", p.focus, p.window),
            ("the focus ring on a group", p.focus, p.group),
        ];
        for (what, fg, bg) in pairs {
            let ratio = contrast(fg, bg);
            println!("{name}: {what}: {ratio:.2}:1");
            if ratio < 3.0 {
                low.push(format!("{name}: {what} {ratio:.2}:1"));
            }
        }
    }
    assert!(low.is_empty(), "below 3:1: {low:#?}");
}

/// Every text style is a size of the scale, the smallest legible at 1× (11 pt); and no window
/// picks a size of its own: the sources name the scale's constants, not numbers.
#[test]
fn one_type_scale() {
    const { assert!(TYPE_SCALE[0] >= 11.0, "the smallest size is under 11 pt") };
    assert!(TYPE_SCALE.windows(2).all(|w| w[0] < w[1]), "{TYPE_SCALE:?}");
    let s = installed(egui::Theme::Light);
    for (text_style, font) in &s.text_styles {
        assert!(
            TYPE_SCALE.contains(&font.size),
            "{text_style:?} is {} pt, not on the scale {TYPE_SCALE:?}",
            font.size
        );
    }
    let mut own = vec![];
    for (file, line, text) in ui_sources() {
        for call in [".size(", "FontId::proportional(", "FontId::new("] {
            if let Some(at) = text.find(call)
                && text[at + call.len()..].starts_with(|c: char| c.is_ascii_digit())
                && !file.ends_with("style.rs")
            {
                own.push(format!("{file}:{line}: {}", text.trim()));
            }
        }
    }
    assert!(own.is_empty(), "sizes off the scale: {own:#?}");
}

/// Spacing sits on the 8-pt grid, in 4-pt half steps inside a control: egui's item and button
/// spacing, a control's height, and every space a window adds between things.
#[test]
fn spacing_is_on_the_grid() {
    let s = installed(egui::Theme::Light);
    let sp = &s.spacing;
    for (what, v) in [
        ("item spacing x", sp.item_spacing.x),
        ("item spacing y", sp.item_spacing.y),
        ("button padding x", sp.button_padding.x),
        ("a control's height", sp.interact_size.y),
    ] {
        assert!(v % 4.0 == 0.0, "{what} is {v}");
    }
    assert!(sp.interact_size.y % 8.0 == 0.0, "{}", sp.interact_size.y);
    let mut off = vec![];
    for (file, line, text) in ui_sources() {
        let Some(at) = text.find("add_space(") else {
            continue;
        };
        let arg = &text[at + "add_space(".len()..];
        let number: String = arg
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        if let Ok(v) = number.parse::<f32>()
            && v % 4.0 != 0.0
        {
            off.push(format!("{file}:{line}: {}", text.trim()));
        }
    }
    assert!(off.is_empty(), "spaces off the grid: {off:#?}");
}

/// The lines of the windows' sources (`src/ui`), with their file and line number.
fn ui_sources() -> Vec<(String, usize, String)> {
    let mut out = vec![];
    let mut dirs = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui")];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let name = path.display().to_string();
                for (i, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                    let code = line.split("//").next().unwrap_or("");
                    out.push((name.clone(), i + 1, code.to_string()));
                }
            }
        }
    }
    out
}

// MARK: - The focus ring

#[derive(Default)]
struct Login;

impl LoginItem for Login {
    fn is_enabled(&mut self) -> bool {
        false
    }

    fn set(&mut self, _: bool) -> std::io::Result<()> {
        Ok(())
    }
}

fn cat_fonts() -> Option<Arc<dyn Fonts + Send + Sync>> {
    Some(Arc::new(BundledFonts::load()))
}

fn model(dark: bool) -> Model {
    let desktop = Desktop::new();
    let modules =
        desktop.load_settings(&catav_core::behavior::settings_storage::MemoryStorage::new());
    let mut m = Model::new(&desktop, AppPrefs::desktop(), modules);
    m.system = System::Linux;
    m.theme = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    m.keyboard = Some(KeyboardAccess::Ok);
    m.detection = Some(Detection::Watching);
    m.stats = Some(StatsData {
        status: "Watching you type".to_string(),
        report: None,
        wpm: None,
        gated: false,
    });
    m
}

/// egui's input for a window of `size` at 1×, with the Tab key pressed `tabs` times.
fn input(size: (f32, f32), tabs: usize) -> RawInput {
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1))),
        time: Some(0.0),
        focused: true,
        ..RawInput::default()
    };
    raw.events = (0..tabs)
        .map(|_| Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        })
        .collect();
    raw.viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(1.0);
    raw
}

/// The pixel at (x, y) of a frame `width` wide.
fn pixel(data: &[u8], width: u32, x: i32, y: i32) -> Color32 {
    let i = (y as usize * width as usize + x as usize) * 4;
    Color32::from_rgb(data[i], data[i + 1], data[i + 2])
}

fn near(a: Color32, b: Color32) -> bool {
    a.r().abs_diff(b.r()) <= 24 && a.g().abs_diff(b.g()) <= 24 && a.b().abs_diff(b.b()) <= 24
}

/// Tabs through `view` from its first control to its last, and at each stop finds the ring: the
/// focus colour on at least a third of the control's outline (a band 3 pixels in and 4 out of
/// its rectangle) where the same frame without the focus has none. Returns how many stops it
/// checked, `most` at most. `scrolls`: the view scrolls its controls into view, so each stop
/// waits for it.
fn rings(name: &str, view: Box<dyn View>, dark: bool, most: usize, scrolls: bool) -> usize {
    let m = model(dark);
    let size = view.size();
    let px = [size.0 as u32, size.1 as u32];
    let focus = palette(dark).focus;
    let mut painter = Painter::new(view, fonts::definitions(None));
    let now = Instant::now();
    for _ in 0..3 {
        painter.paint(input(size, 0), px, &m, now);
    }
    let mut seen = vec![];
    let mut missing = vec![];
    for stop in 1..=most {
        // The Tab, then passes until the control stays put: a scroll area brings it into view
        // two passes after it gains the focus (egui's focus moves at the end of a pass, and the
        // scroll at the end of the next).
        painter.paint(input(size, 1), px, &m, now);
        let ctx = painter.ctx().clone();
        let Some(id) = ctx.memory(|mem| mem.focused()) else {
            break;
        };
        if seen.contains(&id) {
            break;
        }
        seen.push(id);
        let mut rect = None;
        let settle = if scrolls { 3 } else { 1 };
        for pass in 0..8 {
            painter.paint(input(size, 0), px, &m, now);
            let now = ctx.read_response(id).map(|r| r.rect);
            if pass >= settle && now.is_some() && now == rect {
                break;
            }
            rect = now;
        }
        let Some(rect) = rect else {
            continue;
        };
        let focused = painter.frame().data().to_vec();
        // The same place without the focus, then the focus back for the next Tab.
        ctx.memory_mut(|mem| mem.surrender_focus(id));
        painter.paint(input(size, 0), px, &m, now);
        let before = painter.frame().data().to_vec();
        ctx.memory_mut(|mem| mem.request_focus(id));
        painter.paint(input(size, 0), px, &m, now);
        let frame = painter.frame();
        let (w, h) = (frame.width() as i32, frame.height() as i32);
        let outer = rect.expand(4.0);
        let inner = rect.shrink(3.0);
        let (mut band, mut ringed) = (0, 0);
        for y in outer.top().floor() as i32..outer.bottom().ceil() as i32 {
            for x in outer.left().floor() as i32..outer.right().ceil() as i32 {
                if x < 0 || y < 0 || x >= w || y >= h {
                    continue;
                }
                if inner.contains(Pos2::new(x as f32 + 0.5, y as f32 + 0.5)) {
                    continue;
                }
                band += 1;
                let now = pixel(&focused, frame.width(), x, y);
                let was = pixel(&before, frame.width(), x, y);
                if near(now, focus) && !near(was, focus) {
                    ringed += 1;
                }
            }
        }
        let outline = (2.0 * (rect.width() + rect.height())) as i32;
        if ringed * 3 < outline {
            missing.push(format!(
                "{name}: stop {stop} at {rect:?}: {ringed} ring pixels of {band} (outline {outline})"
            ));
        }
    }
    assert!(missing.is_empty(), "no visible focus ring: {missing:#?}");
    seen.len()
}

/// Every control the Tab key reaches shows a ring in the focus colour, in both themes: Settings'
/// tabs and General (switches, the segmented size, buttons), Cat (swatches and accessory
/// tiles), Behavior's first 18 (▶, switches, combos, past the first screen), the stats window
/// (its switch and rows) and the first-run window's Size step (the filled Continue too).
#[test]
fn every_focus_stop_shows_a_ring() {
    let desktop = Desktop::new();
    for dark in [false, true] {
        let settings = |tab: Tab| {
            Box::new(
                SettingsView::new(desktop.clone(), cat_fonts(), "0.1.0")
                    .with_login(Box::new(Login))
                    .on(tab),
            )
        };
        let general = rings("general", settings(Tab::General), dark, 40, false);
        assert!(general >= 8, "general: {general} stops");
        let cat = rings("cat", settings(Tab::Cat), dark, 40, false);
        assert!(cat >= 15, "cat: {cat} stops");
        // Past the first screen (stop 16 on): the scroll area brings each into view. One theme:
        // the scrolling is the same in both, and each stop costs several passes.
        if !dark {
            let behavior = rings("behavior", settings(Tab::Behavior), dark, 18, true);
            assert_eq!(behavior, 18, "behavior");
        }
        let m = model(dark);
        let stats = rings("stats", Box::new(StatsView::new(&m)), dark, 40, false);
        assert!(stats >= 5, "stats: {stats} stops");
        rings(
            "welcome",
            Box::new(WelcomeView::new(desktop.clone(), cat_fonts()).on(Step::Size)),
            dark,
            40,
            false,
        );
    }
}
