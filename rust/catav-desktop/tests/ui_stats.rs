//! The statistics window (`ui::stats`), the Mac's menu bar popover: its controls driven by their
//! labels with `egui_kittest`; the refresh every 2 s that repaints only a changed figure
//! (`ui::painter`); golden PNGs through the app's own raster with the bundled fonts; and, where
//! there is a window system, the popover's place next to the tray icon and its closing when it
//! loses the focus.
//!
//! `CATAV_RECORD_UI=1 cargo test -p catav-desktop --test ui_stats` records the PNGs again.

use catav_core::stats::{DayStats, WeeklyRecap};
use catav_desktop::keys::KeyboardAccess;
use catav_desktop::ui::painter::{Painted, Painter};
use catav_desktop::ui::stats::{REFRESH, StatsView, WIDTH, gold, hover_label};
use catav_desktop::ui::style;
use catav_desktop::ui::{Action, Model, StatsData, System, View, fonts};
use catav_shell::form::Change;
use catav_shell::stats::{Bar, Report};
use egui::{Pos2, RawInput, Rect, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::time::{Duration, Instant};
use tiny_skia::{IntSize, Pixmap};

#[path = "support/golden.rs"]
mod goldens;

fn day(key: &str, keys: i64, wpm: Option<f64>) -> DayStats {
    DayStats {
        keys,
        wpm_sum: wpm.unwrap_or(0.0),
        wpm_count: i64::from(wpm.is_some()),
        ..DayStats::new(key.to_string())
    }
}

/// A Monday with last week behind it: the figures of the golden PNGs.
fn report() -> Report {
    Report {
        today: day("2026-12-07", 2340, Some(41.2)),
        week: vec![
            day("2026-12-01", 1234, None),
            day("2026-12-02", 520, None),
            day("2026-12-03", 3100, None),
            day("2026-12-04", 800, None),
            day("2026-12-05", 0, None),
            day("2026-12-06", 410, None),
            day("2026-12-07", 2340, Some(41.2)),
        ],
        streak: 3,
        recap: Some(WeeklyRecap {
            keys: 8020,
            previous_week_keys: 7000,
            best_day: Some("2026-12-03".to_string()),
            average_wpm: Some(41.2),
        }),
    }
}

fn model(stats: StatsData) -> Model {
    let mut m = Model {
        system: System::Linux,
        stats: Some(stats),
        ..Model::default()
    };
    m.keyboard = Some(KeyboardAccess::Ok);
    m
}

fn data() -> StatsData {
    StatsData {
        status: "Watching you type".to_string(),
        report: Some(report()),
        wpm: Some(44.0),
        gated: false,
    }
}

/// The view under test with its model, and what it asked for since the last call.
struct Form {
    view: StatsView,
    model: Model,
    actions: Vec<Action>,
    pass: Vec<Action>,
    frame: Option<u64>,
    fonts: bool,
}

fn form(model: Model) -> Harness<'static, Form> {
    let view = StatsView::new(&model);
    let size = view.size();
    let state = Form {
        view,
        model,
        actions: vec![],
        pass: vec![],
        frame: None,
        fonts: false,
    };
    Harness::builder()
        .with_size(vec2(size.0, size.1))
        .build_ui_state(
            |ui, f: &mut Form| {
                if !f.fonts {
                    ui.ctx().set_fonts(fonts::definitions(None));
                    style::install(ui.ctx());
                    f.fonts = true;
                }
                let frame = ui.ctx().cumulative_frame_nr();
                if f.frame != Some(frame) {
                    f.actions.append(&mut f.pass);
                    f.frame = Some(frame);
                }
                f.pass = f.view.ui(ui, &f.model);
            },
            state,
        )
}

fn taken(h: &mut Harness<'static, Form>) -> Vec<Action> {
    let f = h.state_mut();
    f.actions.append(&mut f.pass);
    std::mem::take(&mut f.actions)
}

/// The header says what the cat is doing, or "Hidden"; its Show Cat switch asks to show or hide
/// it.
#[test]
fn the_header_shows_the_cat_and_its_switch() {
    let mut h = form(model(data()));
    assert!(h.query_by_label("Watching you type").is_some());
    assert_eq!(
        h.get_by_label("Show Cat").accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    h.get_by_label("Show Cat").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Change(Change::Visible(false))]);

    let mut hidden = model(data());
    hidden.prefs.cat_visible = false;
    let mut h = form(hidden);
    assert!(h.query_by_label("Hidden").is_some());
    assert!(h.query_by_label("Watching you type").is_none());
    h.get_by_label("Show Cat").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Change(Change::Visible(true))]);
}

/// The tiles and the recap say the figures in the Mac's words.
#[test]
fn the_figures_are_in_the_macs_words() {
    let h = form(model(data()));
    for text in [
        "Keys Today",
        "2,340",
        "WPM",
        "44",
        "avg 41",
        "Day Streak",
        "3",
        "This Week",
        "Last week",
        "8,020 keys · +15% · 41 wpm",
    ] {
        assert!(h.query_by_label(text).is_some(), "{text}");
    }
    // Not a Monday: no recap.
    let mut d = data();
    d.report.as_mut().unwrap().recap = None;
    let h = form(model(d));
    assert!(h.query_by_label("Last week").is_none());
    // No typing speed yet: today's average stands in; with none either, a dash.
    let mut d = data();
    d.wpm = None;
    assert!(form(model(d.clone())).query_by_label("41").is_some());
    d.report.as_mut().unwrap().today.wpm_count = 0;
    assert!(form(model(d)).query_by_label("—").is_some());
}

/// A bar says "Tue · 1,234 keys"; today's is gold: the Mac's in dark mode, a deeper one in light
/// (the Mac's #E0A800 reads at 2.0:1 on the window, under the 3:1 a mark needs: `ui_style`).
#[test]
fn a_bar_says_its_day_and_today_is_gold() {
    let bar = Bar {
        label: "Tue",
        keys: 1234,
        today: false,
    };
    assert_eq!(hover_label(&bar), "Tue · 1,234 keys");
    assert_eq!(gold(false), egui::Color32::from_rgb(0xB0, 0x7F, 0x00));
    assert_eq!(gold(true), egui::Color32::from_rgb(0xE9, 0xD8, 0x5A));
}

/// The notices: the keyboard that can't be read (the figures dimmed, no recap) and a closed
/// gate.
#[test]
fn notices_say_what_the_cat_cannot_see() {
    let h = form(model(data()));
    assert!(h.query_by_label_contains("Keyboard").is_none());
    assert!(h.query_by_label_contains("Not looking").is_none());

    let mut m = model(StatsData {
        gated: true,
        ..data()
    });
    m.keyboard = Some(KeyboardAccess::Denied);
    let h = form(m);
    assert!(h.query_by_label("Keyboard access needed").is_some());
    assert!(
        h.query_by_label("Keyboard not readable — see README")
            .is_some()
    );
    assert!(
        h.query_by_label("Not looking — a password field has focus")
            .is_some()
    );
    // Dimmed: the Mac hides the recap while it needs access.
    assert!(h.query_by_label("Last week").is_none());
}

/// The rows: Pause Typing Along asks for the pause, Settings… and Quit Catav for themselves;
/// Nap Now is there only while Sleep is on, and does nothing while the cat is hidden.
#[test]
fn rows_ask_for_what_they_say() {
    let mut h = form(model(data()));
    h.get_by_label("Pause Typing Along").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Change(Change::Paused(true))]);
    h.get_by_label("Nap Now").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Nap]);
    h.get_by_label("Settings…").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::OpenSettings]);
    h.get_by_label("Quit Catav").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Quit]);

    let mut paused = model(data());
    paused.prefs.mirroring_paused = true;
    let mut h = form(paused);
    h.get_by_label("Pause Typing Along").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Change(Change::Paused(false))]);

    // Hidden: Nap Now is there, and asks nothing.
    let mut hidden = model(data());
    hidden.prefs.cat_visible = false;
    let mut h = form(hidden);
    h.get_by_label("Nap Now").click();
    h.run();
    assert_eq!(taken(&mut h), []);

    // Sleep off: no Nap Now.
    let mut asleep_off = model(data());
    asleep_off
        .modules
        .set_on(catav_core::behavior::module::ModuleID::SLEEP, false);
    let h = form(asleep_off);
    assert!(h.query_by_label("Nap Now").is_none());
    assert!(h.query_by_label("Settings…").is_some());
}

/// The window's height follows what it shows: a notice or the recap coming or going changes
/// what the view asks the host for (the keyboard may only be found unreadable after it opened).
#[test]
fn the_window_follows_its_notices() {
    let plain = model(data());
    let mut h = form(plain.clone());
    let height = h.state().view.size().1;
    assert_eq!(height, StatsView::new(&plain).size().1);
    let mut denied = plain;
    denied.keyboard = Some(KeyboardAccess::Denied);
    h.state_mut().model = denied.clone();
    h.run();
    // A notice in the recap's place (the Mac hides the recap then): a card for a card.
    assert_eq!(h.state().view.size().1, StatsView::new(&denied).size().1);
    assert_eq!(h.state().view.size().1, height);
    // A closed gate besides: one card more.
    let mut gated = denied;
    gated.stats.as_mut().unwrap().gated = true;
    h.state_mut().model = gated.clone();
    h.run();
    assert_eq!(h.state().view.size().1, StatsView::new(&gated).size().1);
    assert!(h.state().view.size().1 > height);
}

/// Escape closes it, as a popover is dismissed.
#[test]
fn escape_closes_the_popover() {
    let mut h = form(model(data()));
    h.key_press(egui::Key::Escape);
    h.run();
    assert_eq!(taken(&mut h), [Action::Close]);
    assert!(h.state().view.popover());
}

fn raw(size: (f32, f32)) -> RawInput {
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(size.0, size.1))),
        time: Some(0.0),
        ..RawInput::default()
    };
    raw.viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(1.0);
    raw
}

fn pixels(size: (f32, f32)) -> [u32; 2] {
    [size.0.round() as u32, size.1.round() as u32]
}

/// The next look is 2 s after the pass's own time, the one the loop gave it, not after when the
/// view happened to run: here a pass is given a time 5 s in the past.
#[test]
fn the_next_look_counts_from_the_time_the_pass_was_given() {
    let m = model(data());
    let view = StatsView::new(&m);
    let size = view.size();
    let mut painter = Painter::new(Box::new(view), fonts::definitions(None));
    let t0 = Instant::now() - Duration::from_secs(5);
    painter.paint(raw(size), pixels(size), &m, t0);
    while painter.pass_due().is_some() {
        // egui's own settling (its animations end).
        let at = t0 + Duration::from_millis(50);
        painter.paint(raw(size), pixels(size), &m, at);
        if painter
            .pass_due()
            .is_none_or(|d| d > at + Duration::from_secs(1))
        {
            break;
        }
    }
    let look = painter.due(t0).expect("a look is due");
    assert!(
        look.duration_since(t0) <= REFRESH + Duration::from_millis(51), // the last pass: t0 + 50 ms
        "the look is {:?} after the pass",
        look.duration_since(t0)
    );
}

/// The figures are looked at every 2 s while the window is open, and only a changed one paints:
/// the wake-up is 2 s after the last look; with the same figures the pass is skipped (nothing
/// painted, nothing to present) and the next look is 2 s on; with a new one it paints.
#[test]
fn the_figures_refresh_every_two_seconds_only_when_they_change() {
    let m = model(data());
    let view = StatsView::new(&m);
    let size = view.size();
    let mut painter = Painter::new(Box::new(view), fonts::definitions(None));
    let t0 = Instant::now();
    let first = painter.paint(raw(size), pixels(size), &m, t0);
    assert_eq!(first.painted, Painted::Whole);
    while painter.pass_due().is_some() {
        // egui's own settling (its animations end).
        let at = t0 + Duration::from_millis(50);
        painter.paint(raw(size), pixels(size), &m, at);
        if painter
            .pass_due()
            .is_none_or(|d| d > at + Duration::from_secs(1))
        {
            break;
        }
    }
    let due = painter.due(t0).expect("a look is due");
    let wait = due.duration_since(t0);
    assert!(
        wait >= REFRESH - Duration::from_millis(1) && wait <= REFRESH + Duration::from_millis(500),
        "{wait:?}"
    );
    let passes = painter.counts().passes;

    // Before it: nothing. Then, the same figures: no pass, the next look 2 s later.
    let early = painter.paint_if_due(
        t0 + Duration::from_secs(1),
        || raw(size),
        pixels(size),
        || panic!("a model before it is due"),
    );
    assert_eq!(early.painted, Painted::Nothing);
    let at = due + Duration::from_millis(1);
    let same = painter.paint_if_due(at, || raw(size), pixels(size), || m.clone());
    assert_eq!(same.painted, Painted::Nothing);
    assert_eq!(painter.counts().passes, passes);
    let next = painter.due(at).expect("the next look");
    assert!(next >= at + REFRESH - Duration::from_millis(1), "{next:?}");

    // A new figure: the pass runs and paints.
    let mut typed = data();
    typed.report.as_mut().unwrap().today.keys += 1;
    let changed = model(typed);
    let at = next + Duration::from_millis(1);
    let pass = painter.paint_if_due(at, || raw(size), pixels(size), || changed.clone());
    assert_eq!(pass.painted, Painted::Whole);
    assert_eq!(painter.counts().passes, passes + 1);
}

/// The fixed model of the golden PNGs.
fn golden_model(theme: egui::Theme, access: KeyboardAccess, gated: bool) -> Model {
    let mut m = model(StatsData { gated, ..data() });
    m.theme = theme;
    m.keyboard = Some(access);
    m
}

/// The window at 1×, light and dark, with last week's recap on a Monday, and light with the
/// keyboard unreadable and the gate shut (dimmed figures, two notices), painted as the window
/// paints, against golden PNGs: within 1/255 a channel on 99.9 % of the pixels, as
/// `ui_settings`'s.
#[test]
fn the_window_matches_golden() {
    for (name, m) in [
        (
            "stats-light.png",
            golden_model(egui::Theme::Light, KeyboardAccess::Ok, false),
        ),
        (
            "stats-dark.png",
            golden_model(egui::Theme::Dark, KeyboardAccess::Ok, false),
        ),
        (
            "stats-notices-light.png",
            golden_model(egui::Theme::Light, KeyboardAccess::Denied, true),
        ),
    ] {
        let view = StatsView::new(&m);
        let size = view.size();
        assert_eq!(size.0, WIDTH);
        let mut painter = Painter::new(Box::new(view), fonts::definitions(None));
        let now = Instant::now();
        for _ in 0..3 {
            painter.paint(raw(size), pixels(size), &m, now);
        }
        let frame = painter.frame();
        let shot_size = IntSize::from_wh(frame.width(), frame.height()).unwrap();
        let shot = Pixmap::from_vec(frame.data().to_vec(), shot_size).unwrap();
        goldens::check(name, &shot);
    }
}

/// The window's shapes: with the recap (a Monday), with both notices (no recap then), with
/// neither, and without Nap Now (Sleep off).
fn shapes() -> Vec<(&'static str, Model)> {
    let mut plain = data();
    plain.report.as_mut().unwrap().recap = None;
    let mut no_naps = golden_model(egui::Theme::Light, KeyboardAccess::Ok, false);
    no_naps
        .modules
        .set_on(catav_core::behavior::module::ModuleID::SLEEP, false);
    vec![
        (
            "recap",
            golden_model(egui::Theme::Light, KeyboardAccess::Ok, false),
        ),
        (
            "notices",
            golden_model(egui::Theme::Light, KeyboardAccess::Denied, true),
        ),
        ("plain", model(plain)),
        ("no naps", no_naps),
    ]
}

/// The window is as tall as what it shows. The height it opens at is what the bundled fonts lay
/// out, so opening doesn't resize it, in each of its shapes; in a window taller than that it asks
/// to shrink back; and text set taller than the bundled fonts (a larger system face) makes it
/// taller after its first pass, its last rows still in it, rather than clipped.
#[test]
fn the_window_is_as_tall_as_what_it_shows() {
    let mut resized = vec![];
    for (name, m) in shapes() {
        let view = StatsView::new(&m);
        let opens = view.size();
        let mut painter = Painter::new(Box::new(view), fonts::definitions(None));
        painter.paint(raw(opens), pixels(opens), &m, Instant::now());
        let laid_out = painter.view_mut().size().1;
        if (laid_out - opens.1).abs() >= 1.0 {
            resized.push(format!(
                "{name}: opens {} pt tall, lays out {laid_out}",
                opens.1
            ));
        }
        // In a window taller than it needs (a notice gone since): what it shows, not the window.
        let roomy = (opens.0, opens.1 + 100.0);
        painter.paint(raw(roomy), pixels(roomy), &m, Instant::now());
        let shrunk = painter.view_mut().size().1;
        if (shrunk - opens.1).abs() >= 1.0 {
            resized.push(format!("{name}: {shrunk} pt in a window 100 pt taller"));
        }

        let view = StatsView::new(&m);
        let mut painter = Painter::new(Box::new(view), fonts::definitions(None));
        painter.ctx().all_styles_mut(|s| {
            for font in s.text_styles.values_mut() {
                font.size *= 1.25;
            }
        });
        painter.paint(raw(opens), pixels(opens), &m, Instant::now());
        let taller = painter.view_mut().size().1;
        assert!(
            taller > opens.1 + 1.0,
            "{name}: {taller} pt with taller text, {} with the bundled fonts",
            opens.1
        );
    }
    assert!(resized.is_empty(), "{resized:#?}");
}

#[cfg(any(windows, target_os = "linux"))]
mod host {
    use super::*;
    use catav_desktop::place::{Display, ScreenRect};
    use catav_desktop::tray::Anchor;
    use catav_desktop::ui::Surface;
    use catav_desktop::ui::host::{
        Blur, OsRaise, Outcome, Place, UiWindow, Windows, contexts_alive, popover_origin,
    };
    use winit::application::ApplicationHandler;
    use winit::event::WindowEvent;
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
    use winit::window::WindowId;

    fn display(frame: ScreenRect, work: ScreenRect, scale: f64) -> Display {
        Display {
            id: 1,
            frame,
            work,
            scale,
            primary: true,
        }
    }

    /// 1920 × 1080 with a 40 px taskbar at the bottom (Windows), or a 28 px panel at the top
    /// (GNOME, KDE's default is the bottom).
    fn bottom() -> Display {
        display(
            ScreenRect::new(0, 0, 1920, 1080),
            ScreenRect::new(0, 0, 1920, 1040),
            1.0,
        )
    }

    fn top() -> Display {
        display(
            ScreenRect::new(0, 0, 1920, 1080),
            ScreenRect::new(0, 28, 1920, 1052),
            1.0,
        )
    }

    fn icon(x: i32, y: i32, size: u32) -> Option<Anchor> {
        Some(Anchor {
            x,
            y,
            width: size,
            height: size,
        })
    }

    const SIZE: (f32, f32) = (304.0, 400.0);

    /// Next to the tray icon: centred on it, above a taskbar at the bottom, below a panel at the
    /// top, a few points off; kept inside the work area.
    #[test]
    fn the_popover_opens_next_to_the_tray_icon() {
        // A taskbar icon at the right: above it, centred, and kept off the taskbar (the work
        // area ends at 1040).
        assert_eq!(
            popover_origin(icon(1700, 1048, 32), SIZE, &[bottom()], None),
            Some((1716 - 152, 1040 - 400))
        );
        // An icon with room below the popover: 6 px above it.
        assert_eq!(
            popover_origin(icon(1700, 900, 32), SIZE, &[bottom()], None),
            Some((1716 - 152, 900 - 400 - 6))
        );
        // At the very right: clamped to the work area's edge.
        assert_eq!(
            popover_origin(icon(1888, 1048, 32), SIZE, &[bottom()], None),
            Some((1920 - 304, 1040 - 400))
        );
        // A panel at the top: below the icon.
        assert_eq!(
            popover_origin(icon(1700, 0, 28), SIZE, &[top()], None),
            Some((1714 - 152, 28 + 6))
        );
        // Linux gives a point, not a rectangle.
        let point = Some(Anchor {
            x: 1000,
            y: 10,
            width: 0,
            height: 0,
        });
        assert_eq!(
            popover_origin(point, SIZE, &[top()], None),
            Some((1000 - 152, 28))
        );
        // Scale 2: the size in points doubles, the gap too.
        let hi = display(
            ScreenRect::new(0, 0, 3840, 2160),
            ScreenRect::new(0, 0, 3840, 2080),
            2.0,
        );
        assert_eq!(
            popover_origin(icon(3000, 2090, 64), SIZE, &[hi], None),
            Some((3032 - 304, 2090 - 800 - 12))
        );
        // The icon is on the second display: its work area's.
        let right = display(
            ScreenRect::new(1920, 0, 1920, 1080),
            ScreenRect::new(1920, 0, 1920, 1040),
            1.0,
        );
        assert_eq!(
            popover_origin(
                icon(3800, 1048, 32),
                SIZE,
                &[bottom(), right],
                Some(&bottom())
            ),
            Some((3840 - 304, 1040 - 400))
        );
    }

    /// No place from the panel: the top-right corner of the cat's display's work area, a margin
    /// (16 points) in; none without a display.
    #[test]
    fn without_a_position_the_popover_opens_at_the_top_right() {
        let cat = top();
        assert_eq!(
            popover_origin(None, SIZE, &[cat], Some(&cat)),
            Some((1920 - 304 - 16, 28 + 16))
        );
        assert_eq!(
            popover_origin(None, SIZE, &[cat], None),
            Some((1920 - 304 - 16, 28 + 16))
        );
        assert_eq!(popover_origin(None, SIZE, &[], None), None);
        assert_eq!(popover_origin(icon(10, 10, 16), SIZE, &[], None), None);
        // An anchor on no display: the cat's.
        assert_eq!(
            popover_origin(icon(-500, 10, 16), SIZE, &[cat], Some(&cat)),
            Some((1920 - 304 - 16, 28 + 16))
        );
    }

    /// A popover that loses the focus closes, but not before it has had it: an "unfocused" while
    /// it opens, or for a window that never gets the focus, keeps it open.
    #[test]
    fn the_guard_waits_for_the_focus() {
        let mut blur = Blur::default();
        assert!(!blur.lost(&WindowEvent::Focused(false)));
        assert!(!blur.lost(&WindowEvent::Focused(true)));
        assert!(!blur.lost(&WindowEvent::CloseRequested));
        assert!(blur.lost(&WindowEvent::Focused(false)));
        // Once gone, it is gone: the next "unfocused" is a window that was closed anyway.
        assert!(!blur.lost(&WindowEvent::Focused(false)));
    }

    struct App {
        windows: Windows<UiWindow>,
        step: Step,
        /// What each step saw.
        seen: Vec<String>,
    }

    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Step {
        Start,
        Opened(Instant),
        Done,
    }

    impl App {
        fn id(&self) -> WindowId {
            self.windows.get(Surface::Stats).expect("open").id()
        }

        fn event(&mut self, event: WindowEvent) -> Outcome {
            let id = self.id();
            let model = model(data());
            self.windows.route(id, &event, &|| model.clone());
            if self.windows.is_open(Surface::Stats) {
                Outcome::Keep
            } else {
                Outcome::Close
            }
        }
    }

    impl ApplicationHandler for App {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if self.step != Step::Start {
                return;
            }
            let m = model(data());
            let view = StatsView::new(&m);
            let at = popover_origin(icon(1700, 1048, 32), view.size(), &[bottom()], None);
            self.windows
                .open_or_raise(
                    Surface::Stats,
                    || {
                        UiWindow::open(
                            event_loop,
                            Surface::Stats,
                            Box::new(view),
                            &m,
                            None,
                            Place {
                                at,
                                ..Place::default()
                            },
                        )
                    },
                    &mut OsRaise,
                )
                .expect("a stats window");
            self.step = Step::Opened(Instant::now());
        }

        // The window system's own events are left out: this test sends the focus events itself,
        // in the order it means, whatever the window manager does.
        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            let Step::Opened(at) = self.step else {
                return;
            };
            if at.elapsed() < Duration::from_millis(300) {
                event_loop
                    .set_control_flow(ControlFlow::WaitUntil(at + Duration::from_millis(300)));
                return;
            }
            // Unfocused while opening, or never focused: still open.
            let kept = self.event(WindowEvent::Focused(false));
            self.seen.push(format!("before the focus: {kept:?}"));
            assert_eq!(kept, Outcome::Keep, "closed by an event during opening");
            assert_eq!(contexts_alive(), 1);
            // The model is made only for a redraw: any other event (a hovered bar's cursor moves)
            // builds none.
            let id = self.id();
            self.windows.route(id, &WindowEvent::Occluded(false), &|| {
                panic!("a model was made for an event that doesn't paint")
            });
            // Focused, and an event of another kind: open.
            assert_eq!(self.event(WindowEvent::Focused(true)), Outcome::Keep);
            assert_eq!(self.event(WindowEvent::Occluded(false)), Outcome::Keep);
            // Then it loses the focus: closed whole.
            assert_eq!(self.event(WindowEvent::Focused(false)), Outcome::Close);
            assert!(!self.windows.is_open(Surface::Stats));
            assert_eq!(contexts_alive(), 0);
            assert_eq!(self.windows.due(), None);
            self.step = Step::Done;
            event_loop.exit();
        }
    }

    /// A real stats window, where a window system is to be had: it opens (the first frame painted,
    /// shown), stays open through an "unfocused" before it was ever focused, and closes when it
    /// loses the focus, nothing left behind.
    #[test]
    fn stats_popover_closes_on_focus_loss() {
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_none() {
            eprintln!("no display: the real window's focus test is skipped");
            return;
        }
        let mut builder = EventLoop::builder();
        #[cfg(target_os = "linux")]
        {
            use winit::platform::x11::EventLoopBuilderExtX11;
            builder.with_x11().with_any_thread(true);
        }
        #[cfg(windows)]
        {
            use winit::platform::windows::EventLoopBuilderExtWindows;
            builder.with_any_thread(true);
        }
        let event_loop = match builder.build() {
            Ok(event_loop) => event_loop,
            Err(e) => {
                eprintln!("no event loop ({e}): the real window's focus test is skipped");
                return;
            }
        };
        let mut app = App {
            windows: Windows::new(),
            step: Step::Start,
            seen: vec![],
        };
        event_loop.run_app(&mut app).expect("the loop");
        assert_eq!(
            app.step,
            Step::Done,
            "the focus test didn't finish: {:?}",
            app.seen
        );
    }
}
