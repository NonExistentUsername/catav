//! The first-run window (`ui::welcome`): its steps driven by their labels with `egui_kittest`;
//! when it shows and when Start says it is done; what the Keys step says of the keyboard on
//! Linux and Windows (the OS is the model's `system`, so both render anywhere); the Size step
//! that writes the size; the cats' panes; and golden PNGs of each step, painted through the app's
//! own raster with the bundled fonts, for both OSes, light and dark.
//!
//! `CATAV_RECORD_UI=1 cargo test -p catav-desktop --test ui_welcome` records the PNGs again.

use catav_desktop::keys::KeyboardAccess;
use catav_desktop::store::Store;
use catav_desktop::ui::painter::Painter;
use catav_desktop::ui::pane;
use catav_desktop::ui::settings::privacy::{UDEV_COMMANDS, udev_commands};
use catav_desktop::ui::style;
use catav_desktop::ui::welcome::{self, Step, WelcomeView};
use catav_desktop::ui::{Action, Model, System, View, fonts};
use catav_draw::fonts::BundledFonts;
use catav_draw::raster::Fonts;
use catav_shell::app::Desktop;
use catav_shell::form::{self, Change};
use catav_shell::prefs::{AppPrefs, CatSize};
use egui::{Pos2, RawInput, Rect, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tiny_skia::{IntSize, Pixmap};

#[path = "support/golden.rs"]
mod goldens;

const SIZE: (f32, f32) = welcome::SIZE;

fn cat_fonts() -> Option<Arc<dyn Fonts + Send + Sync>> {
    Some(Arc::new(BundledFonts::load()))
}

fn view(step: Step) -> WelcomeView {
    WelcomeView::new(Desktop::new(), cat_fonts()).on(step)
}

fn model(system: System, keyboard: Option<KeyboardAccess>) -> Model {
    Model {
        system,
        keyboard,
        ..Model::default()
    }
}

/// The view under test with its model, what it asked for (each frame's last pass's actions,
/// as in the app) and the text it asked egui to copy.
struct Form {
    view: WelcomeView,
    model: Model,
    actions: Vec<Action>,
    pass: Vec<Action>,
    copies: Vec<String>,
    frame: Option<u64>,
    fonts: bool,
}

fn form(view: WelcomeView, model: Model) -> Harness<'static, Form> {
    let state = Form {
        view,
        model,
        actions: vec![],
        pass: vec![],
        copies: vec![],
        frame: None,
        fonts: false,
    };
    Harness::builder()
        .with_size(vec2(SIZE.0, SIZE.1))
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
                let copied = ui.ctx().output(|o| {
                    o.commands
                        .iter()
                        .filter_map(|c| match c {
                            egui::OutputCommand::CopyText(t) => Some(t.clone()),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                });
                f.copies.extend(copied);
            },
            state,
        )
}

fn taken(h: &mut Harness<'static, Form>) -> Vec<Action> {
    let f = h.state_mut();
    f.actions.append(&mut f.pass);
    std::mem::take(&mut f.actions)
}

fn click(h: &mut Harness<'static, Form>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

fn scratch(test: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "catav-ui-welcome-{test}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The window walks Hello, Keys, Size, Tips with Continue and back with Back: Back isn't there on
/// the first step, the last step's button is Start, and the dots say where it is.
#[test]
fn the_steps_go_forward_and_back() {
    let mut h = form(
        view(Step::Hello),
        model(System::Linux, Some(KeyboardAccess::Ok)),
    );
    assert!(h.query_by_label("Meet your desk cat").is_some());
    assert!(h.query_by_label("Back").is_none());
    assert!(h.query_by_label("Start").is_none());
    assert!(h.query_by_label("Step 1 of 4").is_some());
    click(&mut h, "Continue");
    assert_eq!(h.state().view.step(), Step::Keys);
    assert!(h.query_by_label("Let the cat see your keys").is_some());
    assert!(h.query_by_label("Step 2 of 4").is_some());
    click(&mut h, "Continue");
    assert!(h.query_by_label("Pick a size").is_some());
    click(&mut h, "Continue");
    assert!(h.query_by_label("You're all set").is_some());
    assert!(h.query_by_label("Continue").is_none());
    assert!(h.query_by_label("Start").is_some());
    click(&mut h, "Back");
    assert_eq!(h.state().view.step(), Step::Size);
    click(&mut h, "Back");
    click(&mut h, "Back");
    assert_eq!(h.state().view.step(), Step::Hello);
    // Going about the steps changes nothing.
    assert_eq!(taken(&mut h), []);
}

/// The first run shows until Start says it is done: Start asks for `OnboardingDone` and to close;
/// that, applied, sets `onboarding_done` and saves; a window closed early asked for nothing, so
/// the file still says no and the window shows at the next launch. The probe never shows it.
#[test]
fn first_run_shows_until_start() {
    let desktop = Desktop::new();
    let dir = scratch("first-run");
    let store = Store::open(&dir).unwrap();
    let mut prefs = store.load_prefs();
    assert!(welcome::due(&prefs, false));
    assert!(!welcome::due(&prefs, true));

    // Through to the last step and closed there (the close button, Alt+F4): nothing asked.
    let mut h = form(
        view(Step::Hello),
        model(System::Linux, Some(KeyboardAccess::Ok)),
    );
    for _ in 0..3 {
        click(&mut h, "Continue");
    }
    assert_eq!(taken(&mut h), []);
    drop(h);
    assert!(welcome::due(&store.load_prefs(), false), "closed early");

    // Start.
    let mut h = form(
        view(Step::Tips),
        model(System::Linux, Some(KeyboardAccess::Ok)),
    );
    click(&mut h, "Start");
    let actions = taken(&mut h);
    assert_eq!(
        actions,
        [Action::Change(Change::OnboardingDone), Action::Close]
    );
    let mut modules =
        desktop.load_settings(&catav_core::behavior::settings_storage::MemoryStorage::new());
    let effects = form::apply(&desktop, &mut prefs, &mut modules, &Change::OnboardingDone);
    assert!(effects.save_prefs);
    store.save_prefs(&prefs).unwrap();
    assert!(
        !welcome::due(&store.load_prefs(), false),
        "Start was pressed"
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The Keys step says what the keyboard reader can do now: on Linux its state, and the README's
/// commands with a Copy button while it can't read; on Windows the SmartScreen warning and no
/// commands. The three promises and the best-effort note show on both.
#[test]
fn keys_step_follows_access_state() {
    let has = |h: &Harness<'static, Form>, text: &str| h.query_by_label(text).is_some();
    let commands = |h: &Harness<'static, Form>| {
        h.query_by_label_contains("sudo udevadm control --reload")
            .is_some()
    };
    let linux = |access| form(view(Step::Keys), model(System::Linux, access));

    let h = linux(None);
    assert!(has(&h, "Looking for the keyboard…"));
    assert!(!commands(&h) && !has(&h, "Copy"));

    for (access, line) in [
        (KeyboardAccess::Denied, "Catav can't read the keyboard"),
        (KeyboardAccess::NoDevices, "No keyboard found"),
    ] {
        let h = linux(Some(access));
        assert!(has(&h, line), "{line}");
        assert!(commands(&h) && has(&h, "Copy"), "{line}");
    }

    let mut h = linux(Some(KeyboardAccess::Denied));
    // It follows the state as the reader says it.
    h.state_mut().model.keyboard = Some(KeyboardAccess::Ok);
    h.run();
    assert!(has(&h, "Catav can read the keyboard"));
    assert!(!commands(&h) && !has(&h, "Copy"));

    for (access, ok) in [(None, false), (Some(KeyboardAccess::Ok), true)] {
        let h = form(view(Step::Keys), model(System::Windows, access));
        assert!(has(&h, welcome::SMARTSCREEN));
        assert!(!commands(&h) && !has(&h, "Copy") && !has(&h, "Catav can read the keyboard"));
        let _ = ok;
    }

    for system in [System::Linux, System::Windows] {
        let h = form(view(Step::Keys), model(system, Some(KeyboardAccess::Ok)));
        for promise in welcome::PROMISES {
            assert!(has(&h, promise), "{promise}");
        }
        assert!(has(&h, welcome::BEST_EFFORT));
    }
    assert_eq!(
        welcome::SMARTSCREEN,
        "Windows may warn that Catav is from an unknown publisher (SmartScreen): choose More info → Run anyway."
    );
    assert_eq!(
        welcome::BEST_EFFORT,
        "Password fields are detected on a best-effort basis, so typed letters don't pop up by default."
    );
}

/// The commands never come without the warning of what they grant, in the Privacy tab's and the
/// README's words: the Keys step shows it with them, and only then.
#[test]
fn the_commands_carry_the_warning() {
    const WARNING: &str =
        "Every program you run can then read and type keys, not only Catav. The README says more.";
    for access in [KeyboardAccess::Denied, KeyboardAccess::NoDevices] {
        let h = form(view(Step::Keys), model(System::Linux, Some(access)));
        assert!(h.query_by_label(WARNING).is_some(), "{access:?}");
    }
    let h = form(
        view(Step::Keys),
        model(System::Linux, Some(KeyboardAccess::Ok)),
    );
    assert!(h.query_by_label(WARNING).is_none());
    let readme =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../README.md"))
            .unwrap();
    assert!(
        readme.contains("every program you run"),
        "the README's warning moved"
    );
}

/// Copy puts the README's commands on the clipboard, and says so.
#[test]
fn copy_puts_the_commands_on_the_clipboard() {
    let mut h = form(
        view(Step::Keys),
        model(System::Linux, Some(KeyboardAccess::Denied)),
    );
    click(&mut h, "Copy");
    assert_eq!(
        h.state().copies.first().map(String::as_str),
        Some(UDEV_COMMANDS)
    );
    assert!(h.query_by_label("Copied").is_some());
}

/// With the rule installed by a package, the Keys step shows (and Copy copies) the commands
/// without the copy.
#[test]
fn the_keys_step_shows_the_commands_for_the_rule_installed() {
    let mut m = model(System::Linux, Some(KeyboardAccess::Denied));
    m.rule_installed = true;
    let mut h = form(view(Step::Keys), m);
    assert!(h.query_by_label_contains("sudo cp").is_none());
    click(&mut h, "Copy");
    assert_eq!(
        h.state().copies.first().map(String::as_str),
        Some(udev_commands(true))
    );
}

/// The commands the window shows are the README's: each line of them is in its "Keyboard access"
/// section, so the two can't drift.
#[test]
fn the_commands_are_the_readmes() {
    let readme =
        std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../README.md"))
            .unwrap();
    for line in UDEV_COMMANDS.lines() {
        assert!(readme.contains(line), "the README lacks {line:?}");
    }
}

/// The Size step's control is General's: a size picked is asked for, and applied it is the cat's
/// width (and saved). The step's cat types "hi".
#[test]
fn size_step_writes_size() {
    let mut h = form(
        view(Step::Size),
        model(System::Linux, Some(KeyboardAccess::Ok)),
    );
    for size in ["Small", "Medium", "Large"] {
        assert!(h.query_by_label(size).is_some(), "{size}");
    }
    click(&mut h, "Small");
    assert_eq!(
        taken(&mut h),
        [Action::Change(Change::Size(CatSize::Small))]
    );

    let desktop = Desktop::new();
    let mut prefs = AppPrefs::desktop();
    let mut modules =
        desktop.load_settings(&catav_core::behavior::settings_storage::MemoryStorage::new());
    let effects = form::apply(
        &desktop,
        &mut prefs,
        &mut modules,
        &Change::Size(CatSize::Small),
    );
    assert!(effects.size && effects.save_prefs);
    assert_eq!(prefs.size, CatSize::Small);

    // The size shown is the model's: a Small model has the Small choice on.
    h.state_mut().model.prefs.size = CatSize::Small;
    h.run();
    assert_eq!(taken(&mut h), []);
}

/// The tips: how to move the cat and stroke it, the tray; Linux adds what to do without one.
#[test]
fn tips_follow_the_os() {
    let linux = form(view(Step::Tips), model(System::Linux, None));
    for tip in [
        "Hold Alt and drag the cat to move it",
        "Stroke its head",
        "The tray icon has stats, naps and Settings",
        "No tray? Launch Catav again to open Settings.",
    ] {
        assert!(linux.query_by_label(tip).is_some(), "{tip}");
    }
    let windows = form(view(Step::Tips), model(System::Windows, None));
    assert!(
        windows
            .query_by_label("The tray icon has stats, naps and Settings")
            .is_some()
    );
    assert!(
        windows
            .query_by_label("No tray? Launch Catav again to open Settings.")
            .is_none()
    );
}

/// A step's cat lives only while the step shows: Hello and Size have one, Keys and Tips none,
/// and none is left when the window is gone.
#[test]
fn a_cat_lives_with_its_step() {
    assert_eq!(pane::alive(), 0);
    let mut h = form(
        view(Step::Hello),
        model(System::Linux, Some(KeyboardAccess::Ok)),
    );
    assert!(h.state_mut().view.pane().is_some());
    assert_eq!(pane::alive(), 1);
    click(&mut h, "Continue");
    assert!(h.state_mut().view.pane().is_none());
    assert_eq!(pane::alive(), 0);
    click(&mut h, "Continue");
    assert!(h.state_mut().view.pane().is_some());
    click(&mut h, "Continue");
    assert_eq!(pane::alive(), 0);
    click(&mut h, "Back");
    assert_eq!(pane::alive(), 1);
    drop(h);
    assert_eq!(pane::alive(), 0);
}

/// The Size step's cat is drawn at the width of the size picked: another size is another picture
/// of the cat within its stage.
#[test]
fn the_size_steps_cat_follows_the_size() {
    let t0 = Instant::now();
    let mut painter = Painter::new(Box::new(view(Step::Size)), fonts::definitions(None));
    let mut m = model(System::Linux, Some(KeyboardAccess::Ok));
    m.prefs.size = CatSize::Large;
    painter.paint(raw(), pixels(), &m, t0);
    let rect = painter
        .pane()
        .and_then(|p| p.rect())
        .expect("the cat is placed");
    let crop = |painter: &Painter| {
        let f = painter.frame();
        let w = f.width() as usize;
        let mut out = vec![];
        for y in rect.y0..rect.y1 {
            let row = (y as usize * w + rect.x0 as usize) * 4;
            out.extend_from_slice(&f.data()[row..row + (rect.x1 - rect.x0) as usize * 4]);
        }
        out
    };
    let large = crop(&painter);
    m.prefs.size = CatSize::Small;
    painter.paint(raw(), pixels(), &m, t0);
    assert_ne!(crop(&painter), large, "the cat didn't change with the size");
}

/// What runs past `limit` (a window's content area, in points at 1×): the widgets AccessKit
/// knows, each with its name and edges.
fn overflow(h: &Harness<'static, Form>, limit: Rect) -> Vec<String> {
    h.root()
        .children_recursive()
        .filter(|n| n.accesskit_node().children().next().is_none())
        .filter_map(|n| {
            let node = n.accesskit_node();
            let b = node.bounding_box()?;
            let inside = b.x0 >= f64::from(limit.left()) - 0.5
                && b.x1 <= f64::from(limit.right()) + 0.5
                && b.y0 >= f64::from(limit.top()) - 0.5
                && b.y1 <= f64::from(limit.bottom()) + 0.5;
            let name = node.label().or(node.value()).unwrap_or_default();
            (!inside).then(|| format!("{name:?} at {b:?}"))
        })
        .collect()
}

/// Every step fits its window at 1× with the bundled fonts, on both OSes and whatever the
/// keyboard's access (Linux's Keys step with the commands is the longest): nothing runs past the
/// page's margins or under the footer's line.
#[test]
fn every_step_fits_its_window() {
    let mut out = vec![];
    for step in Step::ALL {
        for system in [System::Linux, System::Windows] {
            for access in [
                KeyboardAccess::Denied,
                KeyboardAccess::NoDevices,
                KeyboardAccess::Ok,
            ] {
                let mut h = form(view(step), model(system, Some(access)));
                h.run();
                let seen = overflow(&h, Rect::NOTHING).len();
                assert!(seen >= 4, "{step:?}: only {seen} widgets to look at");
                let last = if step == Step::Tips {
                    "Start"
                } else {
                    "Continue"
                };
                let button = h
                    .get_by_label(last)
                    .accesskit_node()
                    .bounding_box()
                    .unwrap();
                // The footer: its line a margin above the buttons.
                let footer = button.y0 as f32 - style::MARGIN;
                let content = Rect::from_min_max(
                    Pos2::new(style::MARGIN, style::MARGIN),
                    Pos2::new(SIZE.0 - style::MARGIN, footer),
                );
                let footer_area = Rect::from_min_max(
                    Pos2::new(style::MARGIN, footer),
                    Pos2::new(SIZE.0 - style::MARGIN, SIZE.1 - style::MARGIN),
                );
                for past in overflow(&h, content) {
                    // The footer's own widgets sit in its area.
                    if !overflow_one(&h, &past, footer_area) {
                        out.push(format!("{step:?} on {system:?}, {access:?}: {past}"));
                    }
                }
            }
        }
    }
    assert!(out.is_empty(), "past the window's content: {out:#?}");
}

/// Whether the widget `past` (as [`overflow`] names it) lies inside `area`.
fn overflow_one(h: &Harness<'static, Form>, past: &str, area: Rect) -> bool {
    !overflow(h, area).iter().any(|o| o == past)
}

/// egui's input for a window of the first-run size at 1×, at egui time 0.
fn raw() -> RawInput {
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE.0, SIZE.1))),
        time: Some(0.0),
        ..RawInput::default()
    };
    raw.viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(1.0);
    raw
}

fn pixels() -> [u32; 2] {
    [SIZE.0 as u32, SIZE.1 as u32]
}

/// How long a step's cat has played in the goldens: the wave is under way, "hi" typed.
const FROZEN: Duration = Duration::from_millis(1000);

/// Every step at 1×, for Linux (the keyboard unreadable, so the commands show) and Windows, light
/// and dark, painted as the window paints it. The panes are frozen at one second in, stepped on
/// the pane's own clock, so the PNGs are the same each run. Within 1/255 a channel on 99.9 % of
/// the pixels, as `ui_raster`'s.
#[test]
fn steps_match_golden() {
    let t0 = Instant::now();
    for (step, name) in [
        (Step::Hello, "hello"),
        (Step::Keys, "keys"),
        (Step::Size, "size"),
        (Step::Tips, "tips"),
    ] {
        for (system, os) in [(System::Linux, "linux"), (System::Windows, "windows")] {
            for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
                let file = format!("welcome-{name}-{os}-{look}.png");
                let mut m = model(system, Some(KeyboardAccess::Denied));
                m.theme = theme;
                let mut painter = Painter::new(Box::new(view(step)), fonts::definitions(None));
                painter.paint(raw(), pixels(), &m, t0);
                // The cat's clock: 20 steps of its own.
                if let Some(pane) = painter.pane() {
                    for i in 1..=20 {
                        pane.step(t0 + FROZEN * i / 20);
                    }
                }
                for _ in 0..2 {
                    painter.paint(raw(), pixels(), &m, t0 + FROZEN);
                }
                let frame = painter.frame();
                let size = IntSize::from_wh(frame.width(), frame.height()).unwrap();
                let shot = Pixmap::from_vec(frame.data().to_vec(), size).unwrap();
                goldens::check(&file, &shot);
            }
        }
    }
}
