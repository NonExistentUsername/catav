//! The Settings window's tabs (`ui::settings`), generated from the core's catalog as on the Mac,
//! driven by their widgets' labels with `egui_kittest`; the ▶ preview's cat pane (`ui::pane`)
//! and the painter that redraws only its rectangle (`ui::painter`, Review Focus 5); and golden
//! PNGs of every tab, painted through the app's own raster with the bundled fonts.
//!
//! `CATAV_RECORD_UI=1 cargo test -p catav-desktop --test ui_settings` records the PNGs again.

use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::{ModuleSettings, SettingValue};
use catav_core::behavior::settings_storage::MemoryStorage;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_core::modules::night_eyes::night_eyes_module::NightEyesModule;
use catav_core::modules::sleep::sleep_module::SleepModule;
use catav_desktop::autostart::LoginItem;
use catav_desktop::keys::KeyboardAccess;
use catav_desktop::secure::Detection;
use catav_desktop::store::Store;
use catav_desktop::ui::painter::{Painted, Painter};
use catav_desktop::ui::settings::privacy::{UDEV_COMMANDS, udev_commands};
use catav_desktop::ui::settings::{SettingsView, Tab};
use catav_desktop::ui::style;
use catav_desktop::ui::{Action, Model, ShortcutUi, System, View, fonts};
use catav_draw::fonts::BundledFonts;
use catav_draw::raster::Fonts;
use catav_shell::app::Desktop;
use catav_shell::form::{self, Change, UNAVAILABLE};
use catav_shell::prefs::{AppPrefs, CatSize};
use catav_shell::shortcut::{Note, Shortcut};
use egui::accesskit::Role;
use egui::{Pos2, RawInput, Rect, ViewportId, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tiny_skia::{IntSize, Pixmap};

#[path = "support/golden.rs"]
mod goldens;

/// The window's size in points.
const SIZE: (f32, f32) = catav_desktop::ui::settings::SIZE;
/// Tall enough to show every Behavior section without scrolling.
const TALL: f32 = 4000.0;

/// The settings as the app starts with them: the desktop's defaults.
fn defaults(desktop: &Desktop) -> ModuleSettings {
    desktop.load_settings(&MemoryStorage::new())
}

fn model(desktop: &Desktop, prefs: AppPrefs, modules: ModuleSettings) -> Model {
    let mut model = Model::new(desktop, prefs, modules);
    model.system = System::Linux;
    model
}

fn cat_fonts() -> Option<Arc<dyn Fonts + Send + Sync>> {
    Some(Arc::new(BundledFonts::load()))
}

/// The OS's login item, stood in for: its state, how often it was read, and whether a change
/// fails.
#[derive(Clone, Default)]
struct FakeLogin {
    on: Rc<Cell<bool>>,
    reads: Rc<Cell<usize>>,
    fail: Rc<Cell<bool>>,
}

impl LoginItem for FakeLogin {
    fn is_enabled(&mut self) -> bool {
        self.reads.set(self.reads.get() + 1);
        self.on.get()
    }

    fn set(&mut self, on: bool) -> std::io::Result<()> {
        if self.fail.get() {
            return Err(std::io::Error::other("the folder is read-only"));
        }
        self.on.set(on);
        Ok(())
    }
}

fn view(desktop: &Desktop) -> SettingsView {
    view_with(desktop, FakeLogin::default())
}

fn view_with(desktop: &Desktop, login: FakeLogin) -> SettingsView {
    SettingsView::new(desktop.clone(), cat_fonts(), "0.1.0").with_login(Box::new(login))
}

/// The view under test with its model, and what it asked for: each frame's last pass's actions
/// (egui may lay a frame out twice; only the last pass counts, as in the app).
struct Form {
    view: SettingsView,
    model: Model,
    actions: Vec<Action>,
    pass: Vec<Action>,
    frame: Option<u64>,
    fonts: bool,
}

fn form(view: SettingsView, model: Model, height: f32) -> Harness<'static, Form> {
    let state = Form {
        view,
        model,
        actions: vec![],
        pass: vec![],
        frame: None,
        fonts: false,
    };
    Harness::builder()
        .with_size(vec2(SIZE.0, height))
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

/// What the view asked for since the last call.
fn taken(h: &mut Harness<'static, Form>) -> Vec<Action> {
    let f = h.state_mut();
    f.actions.append(&mut f.pass);
    std::mem::take(&mut f.actions)
}

/// A fresh folder of this test's own under the temp folder.
fn scratch(test: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "catav-ui-settings-{test}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A feature's switch, by the feature's title: one per section, labelled with it.
fn switch<'h>(h: &'h Harness<'static, Form>, title: &'h str) -> egui_kittest::Node<'h> {
    h.get_by_role_and_label(Role::CheckBox, title)
}

/// About shows the version the view is given, not the crate's, so the goldens hold across releases.
#[test]
fn the_about_tab_shows_the_version_it_is_given() {
    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let v = SettingsView::new(desktop.clone(), cat_fonts(), "9.8.7").on(Tab::About);
    let h = form(v, m, SIZE.1);
    assert!(h.query_by_label("Version 9.8.7").is_some());
}

/// Clicking a feature's switch asks for the change, and the change, applied as the app applies
/// it, is saved: the settings file says so when read again.
#[test]
fn toggling_a_module_saves_it() {
    let desktop = Desktop::new();
    let modules = defaults(&desktop);
    let m = model(&desktop, AppPrefs::desktop(), modules.clone());
    let mut h = form(view(&desktop).on(Tab::Behavior), m, TALL);
    assert_eq!(
        switch(&h, "Sleep").accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
    switch(&h, "Sleep").click();
    h.run();
    let actions = taken(&mut h);
    let change = Change::Module {
        id: ModuleID::SLEEP,
        on: false,
    };
    assert_eq!(actions, [Action::Change(change.clone())]);

    let (mut prefs, mut modules) = (AppPrefs::desktop(), modules);
    let effects = form::apply(&desktop, &mut prefs, &mut modules, &change);
    assert!(effects.save_settings && effects.config);
    let dir = scratch("toggle");
    let store = Store::open(&dir).unwrap();
    store.save_settings(&desktop, &modules).unwrap();
    assert!(!store.load_settings(&desktop).is_on(&SleepModule));
    assert!(defaults(&desktop).is_on(&SleepModule));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A choice is a combo of its labelled values; picking one asks for that value. A stored value
/// the choices don't list shows as "Custom (%g)".
#[test]
fn a_choice_writes_its_value() {
    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let mut h = form(view(&desktop).on(Tab::Behavior), m, TALL);
    let combo = h.get_by_label("Fall asleep after");
    assert_eq!(combo.value().as_deref(), Some("2 minutes"));
    combo.click();
    h.run();
    h.get_by_label("5 minutes").click();
    h.run();
    assert_eq!(
        taken(&mut h),
        [Action::Change(Change::Spec {
            module: ModuleID::SLEEP,
            name: "fallAsleepAfter",
            value: SettingValue::Number(300.0),
        })]
    );

    let mut modules = defaults(&desktop);
    modules.set(SleepModule::FALL_ASLEEP_AFTER, 42.5);
    let m = model(&desktop, AppPrefs::desktop(), modules);
    let h = form(view(&desktop).on(Tab::Behavior), m, TALL);
    assert_eq!(
        h.get_by_label("Fall asleep after").value().as_deref(),
        Some("Custom (42.5)")
    );
}

/// An option shows only while its condition holds (Sleep's bedtime hours only with Bedtime on),
/// and a feature's options only while it is on.
#[test]
fn an_option_shows_only_when_its_condition_holds() {
    let desktop = Desktop::new();
    let shown = |modules: ModuleSettings| {
        let m = model(&desktop, AppPrefs::desktop(), modules);
        let h = form(view(&desktop).on(Tab::Behavior), m, TALL);
        ["Fall asleep after", "Bedtime", "From", "To"]
            .map(|label| h.query_by_label(label).is_some())
    };
    let mut modules = defaults(&desktop);
    assert_eq!(shown(modules.clone()), [true; 4]);
    modules.set(SleepModule::BEDTIME, false);
    assert_eq!(shown(modules.clone()), [true, true, false, false]);
    modules.set_on(ModuleID::SLEEP, false);
    assert_eq!(shown(modules), [false; 4]);
}

/// A feature this computer can't serve is greyed out: "Not available on this system", its switch
/// disabled (clicking it asks for nothing), no ▶ and no options.
#[test]
fn unavailable_sections_are_disabled() {
    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let mut h = form(view(&desktop).on(Tab::Behavior), m, TALL);
    let unavailable: Vec<&str> = desktop
        .catalog()
        .settings_order()
        .iter()
        .filter(|m| !desktop.catalog().availability().is_available(m.id()))
        .map(|m| m.title())
        .collect();
    assert_eq!(unavailable.len(), 3, "{unavailable:?}");
    assert_eq!(h.query_all_by_label(UNAVAILABLE).count(), unavailable.len());
    for title in &unavailable {
        assert!(switch(&h, title).accesskit_node().is_disabled(), "{title}");
        assert!(
            h.query_by_label(&format!("Preview {title}")).is_none(),
            "{title} has a ▶"
        );
    }
    // Popcorn's snack choice isn't offered.
    assert!(h.query_by_label("Snack").is_none());
    switch(&h, "Popcorn while watching videos").click();
    h.run();
    assert_eq!(taken(&mut h), []);
    // An available one is enabled, with its ▶.
    assert!(!switch(&h, "Sleep").accesskit_node().is_disabled());
    assert!(h.query_by_label("Preview Sleep").is_some());
}

/// General's size picker asks for the size, which applied resizes the cat: `apply` says so, and
/// the cat's width at that size is the size's.
#[test]
fn size_change_resizes_the_cat() {
    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let mut h = form(view(&desktop), m, SIZE.1);
    h.get_by_label("Small").click();
    h.run();
    let actions = taken(&mut h);
    assert_eq!(actions, [Action::Change(Change::Size(CatSize::Small))]);

    let (mut prefs, mut modules) = (AppPrefs::desktop(), defaults(&desktop));
    let effects = form::apply(
        &desktop,
        &mut prefs,
        &mut modules,
        &Change::Size(CatSize::Small),
    );
    assert!(effects.size && effects.save_prefs);
    let mut driver = desktop.driver(&prefs, modules, PhysicalLayout::PcAnsi, 42, None);
    assert!(driver.set_width(prefs.size.width(), 1.0));
    assert_eq!(driver.viewport().map(|v| v.width), Some(140));

    // The pop-ups' switch, off by default.
    let popups = h.get_by_label("Show typed characters above keys");
    assert_eq!(
        popups.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    popups.click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Change(Change::ShowPopups(true))]);
    assert!(
        h.query_by_label("Hold Alt and drag the cat to move it")
            .is_some()
    );
}

/// "Open at login" is the OS's state: read when General opens (and again each time it opens),
/// set when the switch is clicked, and read back; a change that fails says why beside the switch
/// and leaves the switch as the OS has it.
#[test]
fn open_at_login_is_the_oss_state() {
    let desktop = Desktop::new();
    let login = FakeLogin::default();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let mut h = form(view_with(&desktop, login.clone()), m, SIZE.1);
    let toggled =
        |h: &Harness<'static, Form>| h.get_by_label("Open at login").accesskit_node().toggled();
    assert_eq!(toggled(&h), Some(egui::accesskit::Toggled::False));
    h.run();
    h.run();
    assert_eq!(
        login.reads.get(),
        1,
        "read when General opened, not each pass"
    );

    // Turned on elsewhere: General shows it the next time it opens.
    login.on.set(true);
    h.get_by_role_and_label(Role::Button, "Cat").click();
    h.run();
    h.get_by_role_and_label(Role::Button, "General").click();
    h.run();
    assert_eq!(login.reads.get(), 2);
    assert_eq!(toggled(&h), Some(egui::accesskit::Toggled::True));

    // Off and on again through the switch; no app change is asked of the cat.
    h.get_by_label("Open at login").click();
    h.run();
    assert!(!login.on.get());
    assert_eq!(toggled(&h), Some(egui::accesskit::Toggled::False));
    assert_eq!(taken(&mut h), []);
    h.get_by_label("Open at login").click();
    h.run();
    assert!(login.on.get());
    assert!(h.query_by_label_contains("Couldn't change").is_none());

    // A refusal: said beside the switch; the switch is as the OS has it.
    login.fail.set(true);
    h.get_by_label("Open at login").click();
    h.run();
    assert!(login.on.get());
    assert_eq!(toggled(&h), Some(egui::accesskit::Toggled::True));
    assert!(
        h.query_by_label_contains("Couldn't change it: the folder is read-only")
            .is_some()
    );
}

/// The hide shortcut's recorder: the shortcut in the OS's words, [Record], [Clear]. Record asks
/// the app to listen (and becomes Cancel); Clear asks to clear it; the notes show beside it.
#[test]
fn the_recorder_asks_and_shows() {
    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let mut h = form(view(&desktop), m, SIZE.1);
    assert!(h.query_by_label("Show or hide the cat").is_some());
    assert!(h.query_by_label("Ctrl+Alt+Super+C").is_some());
    h.get_by_label("Record").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Record(true)]);

    // Recording: the box asks for a shortcut, Record is Cancel, a chord that isn't one is told.
    h.state_mut().model.shortcut = ShortcutUi {
        recording: true,
        note: Some(Note::Invalid),
    };
    h.run();
    assert!(h.query_by_label("Type a shortcut…").is_some());
    assert!(h.query_by_label("Ctrl+Alt+Super+C").is_none());
    assert!(
        h.query_by_label("Use Ctrl, Alt or Super with a key")
            .is_some()
    );
    h.get_by_label("Cancel").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Record(false)]);

    // Another app has it: the shortcut stays, with the note.
    h.state_mut().model.shortcut = ShortcutUi {
        recording: false,
        note: Some(Note::Taken),
    };
    h.run();
    assert!(h.query_by_label("Ctrl+Alt+Super+C").is_some());
    assert!(h.query_by_label("Another app uses this shortcut").is_some());

    // Clear.
    h.get_by_label("Clear").click();
    h.run();
    assert_eq!(
        taken(&mut h),
        [
            Action::Record(false),
            Action::Change(Change::HideShortcut(None))
        ]
    );
    // None set: its box says so, and there is nothing to clear; another is recorded the same.
    let mine = Shortcut {
        modifiers: catav_core::input::key_event::ModifierSet::CONTROL
            | catav_core::input::key_event::ModifierSet::SHIFT,
        code: catav_core::keyboard::key_code::KeyCode::F5,
    };
    h.state_mut().model.prefs.hide_shortcut = None;
    h.state_mut().model.shortcut = ShortcutUi::default();
    h.run();
    assert!(h.query_by_label("None").is_some());
    h.state_mut().model.prefs.hide_shortcut = Some(mine);
    h.run();
    assert!(h.query_by_label("Ctrl+Shift+F5").is_some());
}

/// Leaving General while the recorder listens stops it (else the next chord typed anywhere would
/// become the shortcut); leaving it when not recording asks for nothing.
#[test]
fn leaving_general_ends_recording() {
    let desktop = Desktop::new();
    let mut m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    m.shortcut = ShortcutUi {
        recording: true,
        note: None,
    };
    let mut h = form(view(&desktop), m, SIZE.1);
    h.run();
    taken(&mut h);
    h.get_by_role_and_label(Role::Button, "Cat").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::Record(false)]);

    // Not recording: no action for a tab change.
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let mut h = form(view(&desktop), m, SIZE.1);
    h.run();
    h.get_by_role_and_label(Role::Button, "Cat").click();
    h.run();
    assert_eq!(taken(&mut h), []);
}

/// "Reset Statistics…" asks first: the statistics go only once the question is answered with
/// "Reset Statistics"; "Cancel" leaves them.
#[test]
fn reset_stats_asks_first() {
    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let mut h = form(view(&desktop).on(Tab::Privacy), m, SIZE.1);
    let question = "Reset all typing statistics?";
    assert!(h.query_by_label(question).is_none());
    h.get_by_label("Reset Statistics…").click();
    h.run();
    assert_eq!(taken(&mut h), []);
    assert!(h.query_by_label(question).is_some());
    h.get_by_label("Cancel").click();
    h.run();
    assert_eq!(taken(&mut h), []);
    assert!(h.query_by_label(question).is_none());

    h.get_by_label("Reset Statistics…").click();
    h.run();
    h.get_by_label("Reset Statistics").click();
    h.run();
    assert_eq!(taken(&mut h), [Action::ResetStats]);
    assert!(h.query_by_label(question).is_none());
}

/// Privacy says where the typing stays, what the keyboard and the password-field watcher can do,
/// and on Linux how to let the cat read the keyboard (the README's udev rule).
#[test]
fn privacy_says_what_the_app_can_see() {
    let desktop = Desktop::new();
    let mut m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    m.keyboard = Some(KeyboardAccess::Denied);
    m.detection = Some(Detection::Unavailable);
    let h = form(view(&desktop).on(Tab::Privacy), m.clone(), SIZE.1);
    assert!(
        h.query_by_label_contains("stays on this computer")
            .is_some()
    );
    assert!(h.query_by_label_contains("70-catav-input.rules").is_some());
    assert!(h.query_by_label_contains("best effort").is_some());

    m.system = System::Windows;
    m.keyboard = Some(KeyboardAccess::Ok);
    let h = form(view(&desktop).on(Tab::Privacy), m, SIZE.1);
    assert!(h.query_by_label_contains("70-catav-input.rules").is_none());
}

/// A package installed the rule: the commands skip the copy, reload the rules, and the note says
/// that logging out and in also works.
#[test]
fn the_commands_skip_the_copy_when_a_package_installed_the_rule() {
    let commands = udev_commands(true);
    assert!(!commands.contains("cp"), "{commands}");
    assert!(commands.contains("udevadm control --reload"));
    assert!(commands.contains("udevadm trigger --subsystem-match=input"));
    assert!(udev_commands(true).lines().count() >= 1);
    let note = catav_desktop::ui::settings::privacy::udev_note(true);
    assert!(note.contains("log out and back in"), "{note}");
}

/// Without a package, the rule is copied from the download, as the README says.
#[test]
fn the_commands_copy_the_rule_from_the_download_otherwise() {
    assert_eq!(udev_commands(false), UDEV_COMMANDS);
    assert!(UDEV_COMMANDS.contains("sudo cp catav-desktop/70-catav-input.rules"));
}

/// Privacy shows the commands for whether the rule is installed.
#[test]
fn privacy_shows_the_commands_for_the_rule_installed() {
    let desktop = Desktop::new();
    let mut m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    m.keyboard = Some(KeyboardAccess::Denied);
    let h = form(view(&desktop).on(Tab::Privacy), m.clone(), SIZE.1);
    assert!(h.query_by_label_contains("sudo cp").is_some());
    m.rule_installed = true;
    let h = form(view(&desktop).on(Tab::Privacy), m, SIZE.1);
    assert!(h.query_by_label_contains("sudo cp").is_none());
    assert!(h.query_by_label_contains("udevadm control").is_some());
}

/// Night eyes' place: estimated from the time zone's city, as the time sense resolves it; a
/// place set elsewhere (a settings file from a Mac) shows as degrees, and Clear forgets it.
#[test]
fn location_is_estimated_from_the_time_zone() {
    let desktop = Desktop::new();
    let mut m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    m.zone = Some("America/New_York".to_string());
    let h = form(view(&desktop).on(Tab::Behavior), m.clone(), TALL);
    assert!(
        h.query_by_label("Estimated from your time zone (New York)")
            .is_some()
    );
    assert!(h.get_by_label("Clear").accesskit_node().is_disabled());

    let mut modules = defaults(&desktop);
    modules.set(NightEyesModule::LOCATED, true);
    modules.set(NightEyesModule::LATITUDE, 51.5);
    modules.set(NightEyesModule::LONGITUDE, -0.1);
    let mut m = model(&desktop, AppPrefs::desktop(), modules);
    m.zone = None;
    let mut h = form(view(&desktop).on(Tab::Behavior), m, TALL);
    assert!(h.query_by_label("51.5°N, 0.1°W").is_some());
    h.get_by_label("Clear").click();
    h.run();
    assert_eq!(
        taken(&mut h),
        [Action::Change(Change::ClearLocation {
            module: ModuleID::NIGHT_EYES
        })]
    );
}

/// The widgets AccessKit knows that run past `limit` (in points at 1×), each with its name and
/// edges; `x_only`: only past its sides (a page that scrolls).
fn overflow(h: &Harness<'static, Form>, limit: Rect, x_only: bool) -> Vec<String> {
    h.root()
        .children_recursive()
        .filter(|n| n.accesskit_node().children().next().is_none())
        .filter_map(|n| {
            let node = n.accesskit_node();
            let b = node.bounding_box()?;
            let across =
                b.x0 >= f64::from(limit.left()) - 0.5 && b.x1 <= f64::from(limit.right()) + 0.5;
            let down =
                b.y0 >= f64::from(limit.top()) - 0.5 && b.y1 <= f64::from(limit.bottom()) + 0.5;
            let name = node.label().or(node.value()).unwrap_or_default();
            (!(across && (x_only || down))).then(|| format!("{name:?} at {b:?}"))
        })
        .collect()
}

/// Every tab fits the window at 1× with the bundled fonts, on both OSes: nothing runs past the
/// page's margins; on the tabs that scroll (Behavior, Privacy), nothing past its sides.
#[test]
fn every_tab_fits_the_window() {
    let desktop = Desktop::new();
    let mut out = vec![];
    for system in [System::Linux, System::Windows] {
        for tab in Tab::ALL {
            let mut m = golden_model(&desktop, egui::Theme::Light);
            m.system = system;
            let mut h = form(view(&desktop).on(tab), m, SIZE.1);
            h.run();
            let seen = overflow(&h, Rect::NOTHING, false).len();
            assert!(seen >= 5, "{tab:?}: only {seen} widgets to look at");
            let page = Rect::from_min_max(
                Pos2::new(style::MARGIN, 0.0),
                Pos2::new(SIZE.0 - style::MARGIN, SIZE.1 - style::MARGIN),
            );
            let scrolls = matches!(tab, Tab::Behavior | Tab::Privacy);
            for past in overflow(&h, page, scrolls) {
                out.push(format!("{tab:?} on {system:?}: {past}"));
            }
        }
    }
    assert!(out.is_empty(), "past the window's page: {out:#?}");
}

/// egui's input for a window of the Settings size at `ppp`, at egui time 0.
fn raw(ppp: f32) -> RawInput {
    let mut raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(SIZE.0, SIZE.1))),
        time: Some(0.0),
        ..RawInput::default()
    };
    raw.viewports
        .entry(ViewportId::ROOT)
        .or_default()
        .native_pixels_per_point = Some(ppp);
    raw
}

fn pixels(ppp: f32) -> [u32; 2] {
    [(SIZE.0 * ppp).round() as u32, (SIZE.1 * ppp).round() as u32]
}

/// A painter for `view`, painted until egui asks for nothing more (its clock moving on a
/// second a pass, so its animations end), the pane's clock at `now`.
fn settled(view: SettingsView, model: &Model, now: Instant) -> Painter {
    let mut painter = Painter::new(Box::new(view), fonts::definitions(None));
    let pass = painter.paint(raw(1.0), pixels(1.0), model, now);
    assert_eq!(pass.painted, Painted::Whole);
    for i in 1..10 {
        if painter.pass_due().is_none() {
            break;
        }
        let mut input = raw(1.0);
        input.time = Some(f64::from(i));
        painter.paint(input, pixels(1.0), model, now);
    }
    assert_eq!(
        painter.pass_due(),
        None,
        "egui keeps asking to paint: {:?}",
        painter.ctx().repaint_causes()
    );
    painter
}

/// Settings left open and untouched paints nothing, on every tab without a cat pane.
#[test]
fn untouched_settings_paint_nothing() {
    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let now = Instant::now();
    for tab in [Tab::General, Tab::Behavior, Tab::Privacy, Tab::About] {
        let painter = settled(view(&desktop).on(tab), &m, now);
        assert_eq!(painter.due(now), None, "{tab:?}");
    }
}

/// Review Focus 5: with the form unchanged and a preview's frame due, only the pane's pixels are
/// redrawn and presented: egui doesn't run, the damage lies inside the pane's rectangle, and
/// nothing outside it changes.
#[test]
fn a_preview_redraws_only_its_rect() {
    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let t0 = Instant::now();
    let mut painter = settled(view(&desktop).previewing(ModuleID::REACTIONS), &m, t0);
    let pane = painter.pane().expect("Reactions' preview plays").rect();
    let pane = pane.expect("the pane is placed in the window");
    let due = painter.due(t0).expect("the preview's next frame");
    assert_eq!(Some(due), painter.pane_due());
    let before = painter.frame().clone();

    let (mut laid_out, mut modelled) = (false, false);
    let at = due + Duration::from_millis(5);
    let pass = painter.paint_if_due(
        at,
        || {
            laid_out = true;
            raw(1.0)
        },
        pixels(1.0),
        || {
            modelled = true;
            m.clone()
        },
    );
    assert!(!laid_out, "egui ran for a preview's frame");
    assert!(!modelled, "the app's model was made for a preview's frame");
    let Painted::Rect(damage) = pass.painted else {
        panic!("not the pane's damage: {:?}", pass.painted);
    };
    let inside = |r: catav_draw::raster::PixelRect, x: i32, y: i32| {
        x >= r.x0 && x < r.x1 && y >= r.y0 && y < r.y1
    };
    assert!(
        damage.x0 >= pane.x0
            && damage.y0 >= pane.y0
            && damage.x1 <= pane.x1
            && damage.y1 <= pane.y1,
        "{damage:?} outside the pane's {pane:?}"
    );
    let after = painter.frame();
    let width = after.width() as i32;
    let mut changed = 0;
    for (i, (a, b)) in before
        .data()
        .chunks_exact(4)
        .zip(after.data().chunks_exact(4))
        .enumerate()
    {
        let (x, y) = (i as i32 % width, i as i32 / width);
        if a != b {
            assert!(
                inside(damage, x, y),
                "({x}, {y}) changed outside {damage:?}"
            );
            changed += 1;
        }
    }
    assert!(changed > 0, "the preview's frame drew nothing");

    // Input: egui lays the window out again, and the whole frame is presented.
    painter.wake(at);
    let pass = painter.paint_if_due(
        at + Duration::from_millis(20),
        || raw(1.0),
        pixels(1.0),
        || m.clone(),
    );
    assert_eq!(pass.painted, Painted::Whole);
}

/// FW4: a preview in a window that lost the focus or is covered rests: it holds its frame and
/// asks for none (nothing is due, a pass the window needs draws the same cat), and goes on when
/// the window has the focus again.
#[test]
fn a_resting_preview_holds_its_frame() {
    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let t0 = Instant::now();
    let mut painter = settled(view(&desktop).previewing(ModuleID::REACTIONS), &m, t0);
    let pane = painter.pane().and_then(|p| p.rect()).expect("the pane");
    let pane_pixels = |painter: &Painter| {
        let frame = painter.frame();
        let width = frame.width() as i32;
        let mut out = vec![];
        for y in pane.y0..pane.y1 {
            let row = (y * width) as usize * 4;
            out.extend_from_slice(
                &frame.data()[row + pane.x0 as usize * 4..row + pane.x1 as usize * 4],
            );
        }
        out
    };
    // A few frames, then the window loses the focus.
    let mut now = t0;
    for _ in 0..3 {
        now = painter.pane_due().expect("the preview plays").max(now);
        painter.paint_if_due(now, || raw(1.0), pixels(1.0), || m.clone());
    }
    let frames = painter.counts().pane_frames;
    painter.rest(true, now);
    assert_eq!(painter.pane_due(), None, "a resting pane asks for a frame");
    assert_eq!(
        painter.due(now),
        None,
        "something is due in a resting window"
    );
    let held = pane_pixels(&painter);

    // Minutes later: nothing to paint at the loop's turn.
    let later = now + Duration::from_secs(120);
    let pass = painter.paint_if_due(later, || raw(1.0), pixels(1.0), || m.clone());
    assert_eq!(pass.painted, Painted::Nothing);
    // A pass the window needs (the OS lost its pixels, the pointer moved over it) draws the cat
    // as it was, and asks for no frame after.
    painter.wake(later);
    let pass = painter.paint_if_due(later, || raw(1.0), pixels(1.0), || m.clone());
    assert_eq!(pass.painted, Painted::Whole);
    assert_eq!(pane_pixels(&painter), held, "the resting cat moved");
    assert_eq!(painter.pane_due(), None);
    assert_eq!(painter.counts().pane_frames, frames);

    // The focus back: the preview's next frame is due at once, and it plays on.
    let back = later + Duration::from_secs(1);
    painter.rest(false, back);
    let due = painter.pane_due().expect("the preview plays again");
    assert!(due <= back, "{due:?} after {back:?}");
    painter.paint_if_due(back, || raw(1.0), pixels(1.0), || m.clone());
    assert_eq!(painter.counts().pane_frames, frames + 1);
    assert!(painter.pane_due().is_some_and(|at| at > back));
}

/// Review Focus 5: Settings closed in the middle of a ▶ preview leaves nothing behind: the
/// windows have nothing due, and no pane is alive.
#[cfg(any(windows, target_os = "linux"))]
#[test]
fn closed_settings_stop_repainting() {
    use catav_desktop::ui::host::{Host, Outcome, Raise, Windows};
    use catav_desktop::ui::{Surface, pane};
    use winit::event::WindowEvent;
    use winit::window::WindowId;

    /// A window as the host drives it, painted by the real painter, without the OS.
    struct Hosted(Painter);

    impl Host for Hosted {
        fn id(&self) -> WindowId {
            WindowId::from(7)
        }
        fn window_event(
            &mut self,
            event: &WindowEvent,
            _: &dyn Fn() -> Model,
        ) -> (Vec<Action>, Outcome) {
            match event {
                WindowEvent::CloseRequested | WindowEvent::Destroyed => (vec![], Outcome::Close),
                _ => (vec![], Outcome::Keep),
            }
        }
        fn due(&self) -> Option<Instant> {
            self.0.due(Instant::now())
        }
        fn paint_if_due(
            &mut self,
            now: Instant,
            model: &dyn Fn() -> Model,
        ) -> (Vec<Action>, Outcome) {
            let pass = self.0.paint_if_due(now, || raw(1.0), pixels(1.0), model);
            (pass.actions, Outcome::Keep)
        }
    }

    struct NoRaise;
    impl Raise<Hosted> for NoRaise {
        fn raise(&mut self, _: &Hosted) {}
    }

    let desktop = Desktop::new();
    let m = model(&desktop, AppPrefs::desktop(), defaults(&desktop));
    let t0 = Instant::now();
    let mut windows = Windows::<Hosted>::new();
    windows
        .open_or_raise(
            Surface::Settings,
            || {
                let view = view(&desktop).previewing(ModuleID::REACTIONS);
                let mut painter = Painter::new(Box::new(view), fonts::definitions(None));
                painter.paint(raw(1.0), pixels(1.0), &m, t0);
                Ok(Hosted(painter))
            },
            &mut NoRaise,
        )
        .unwrap();
    assert_eq!(pane::alive(), 1);
    assert!(windows.due().is_some(), "the preview plays");
    // A frame or two of it.
    let model = || m.clone();
    windows.paint_if_due(t0 + Duration::from_millis(100), &model);
    windows.paint_if_due(t0 + Duration::from_millis(200), &model);

    let routed = windows.route(WindowId::from(7), &WindowEvent::CloseRequested, &|| {
        m.clone()
    });
    assert_eq!(routed, Some((Surface::Settings, vec![])));
    assert!(!windows.is_open(Surface::Settings));
    assert_eq!(windows.due(), None);
    assert_eq!(pane::alive(), 0);
}

/// The fixed model of the golden PNGs.
fn golden_model(desktop: &Desktop, theme: egui::Theme) -> Model {
    let mut m = model(desktop, AppPrefs::desktop(), defaults(desktop));
    m.theme = theme;
    m.keyboard = Some(KeyboardAccess::Denied);
    m.detection = Some(Detection::Watching);
    m.zone = Some("Europe/Kyiv".to_string());
    m
}

/// Every tab at 1×, light and dark, painted as the window paints it (the Cat tab's demo cat and
/// the accessory portraits included), against golden PNGs: within 1/255 a channel on 99.9 % of
/// the pixels, as `ui_raster`'s.
#[test]
fn tabs_match_golden() {
    let desktop = Desktop::new();
    let now = Instant::now();
    for tab in Tab::ALL {
        for (theme, look) in [(egui::Theme::Light, "light"), (egui::Theme::Dark, "dark")] {
            let name = format!("settings-{}-{look}.png", tab.title().to_lowercase());
            let m = golden_model(&desktop, theme);
            let mut painter =
                Painter::new(Box::new(view(&desktop).on(tab)), fonts::definitions(None));
            for _ in 0..3 {
                painter.paint(raw(1.0), pixels(1.0), &m, now);
            }
            let frame = painter.frame();
            let size = IntSize::from_wh(frame.width(), frame.height()).unwrap();
            let shot = Pixmap::from_vec(frame.data().to_vec(), size).unwrap();
            goldens::check(&name, &shot);
        }
    }
}
