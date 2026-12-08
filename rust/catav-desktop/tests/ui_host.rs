//! The window host (`ui::host`): Settings, the stats window and the first-run window on the
//! app's one winit loop, each made when opened and dropped when closed, its events routed by
//! window id.
//!
//! - Closing one of them (its close button, Alt+F4, the window manager) closes
//!   only it; a closed window's late `Destroyed` reaches nobody (on Linux the cat's presenter
//!   would read it as its own close, and quit).
//! - Opening or raising one never goes through winit's `focus_window`, which on
//!   Windows injects an Alt press the key reader would read: only through the
//!   [`Raise`] seam (Windows: `SetForegroundWindow`).
//! - Settings closed costs nothing: no egui context, nothing due.

#![cfg(any(windows, target_os = "linux"))]

use catav_desktop::place::{Display, ScreenRect};
use catav_desktop::ui::host::{
    CatWindow, Host, Outcome, Place, Raise, Routed, UiError, UiWindow, Windows, centred,
    contexts_alive, route_event,
};
use catav_desktop::ui::{Action, Model, Surface};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;
use winit::event::WindowEvent;
use winit::window::WindowId;

/// What a fake window was asked, in order.
type Calls = Rc<RefCell<Vec<String>>>;

/// A window as the host drives it, without the OS: it closes on `CloseRequested` and
/// `Destroyed`, as `UiWindow` does, and records everything it is asked.
struct FakeWindow {
    id: WindowId,
    calls: Calls,
}

impl FakeWindow {
    fn new(id: u64, calls: &Calls) -> FakeWindow {
        FakeWindow {
            id: WindowId::from(id),
            calls: calls.clone(),
        }
    }
}

impl Host for FakeWindow {
    fn id(&self) -> WindowId {
        self.id
    }

    fn window_event(
        &mut self,
        event: &WindowEvent,
        _: &dyn Fn() -> Model,
    ) -> (Vec<Action>, Outcome) {
        self.calls.borrow_mut().push(format!("event {event:?}"));
        match event {
            WindowEvent::CloseRequested | WindowEvent::Destroyed => (vec![], Outcome::Close),
            _ => (vec![], Outcome::Keep),
        }
    }

    fn due(&self) -> Option<Instant> {
        None
    }

    fn paint_if_due(&mut self, _: Instant, _: &dyn Fn() -> Model) -> (Vec<Action>, Outcome) {
        self.calls.borrow_mut().push("paint".to_string());
        (vec![], Outcome::Keep)
    }
}

/// The cat's window as the loop routes to it (Linux's presenter), recording its events.
struct FakeCat {
    id: WindowId,
    events: Vec<WindowEvent>,
}

impl CatWindow for FakeCat {
    fn id(&self) -> WindowId {
        self.id
    }

    fn window_event(&mut self, event: &WindowEvent) {
        self.events.push(event.clone());
    }
}

/// The raise seam, recording the windows it raised.
#[derive(Default)]
struct Recorder {
    raised: Vec<WindowId>,
}

impl Raise<FakeWindow> for Recorder {
    fn raise(&mut self, window: &FakeWindow) {
        self.raised.push(window.id);
    }
}

impl Raise<UiWindow> for Recorder {
    fn raise(&mut self, window: &UiWindow) {
        self.raised.push(window.id());
    }
}

/// A Settings window's `CloseRequested` or `Destroyed` closes it alone; the same
/// events for it after it closed (the window manager's late `Destroyed`) go nowhere; the cat's
/// presenter sees none of them, while its own window's events still reach it.
#[test]
fn closing_a_window_keeps_the_cat() {
    let model = Model::default();
    let calls = Calls::default();
    let mut cat = FakeCat {
        id: WindowId::from(1),
        events: vec![],
    };
    let mut windows = Windows::<FakeWindow>::new();
    let mut raise = Recorder::default();
    let mut next = 2;
    for close in [WindowEvent::CloseRequested, WindowEvent::Destroyed] {
        let id = WindowId::from(next);
        windows
            .open_or_raise(
                Surface::Settings,
                || Ok(FakeWindow::new(next, &calls)),
                &mut raise,
            )
            .unwrap();
        next += 1;
        // Before it closed: only it goes.
        assert_eq!(
            route_event(&mut windows, Some(&mut cat), id, &close, &|| model.clone()),
            Routed::Ui(Surface::Settings, vec![])
        );
        assert!(!windows.is_open(Surface::Settings), "{close:?}");
        // After: its late events are nobody's.
        for late in [WindowEvent::CloseRequested, WindowEvent::Destroyed] {
            assert_eq!(
                route_event(&mut windows, Some(&mut cat), id, &late, &|| model.clone()),
                Routed::Nobody,
                "{late:?} after {close:?}"
            );
            // Windows' cat window isn't winit's: there too.
            assert_eq!(
                route_event(&mut windows, None, id, &late, &|| model.clone()),
                Routed::Nobody
            );
        }
    }
    assert!(cat.events.is_empty(), "{:?}", cat.events);

    // Another window's event while Settings is open: not Settings', not the cat's.
    windows
        .open_or_raise(
            Surface::Settings,
            || Ok(FakeWindow::new(9, &calls)),
            &mut raise,
        )
        .unwrap();
    let elsewhere = WindowId::from(77);
    assert_eq!(
        route_event(
            &mut windows,
            Some(&mut cat),
            elsewhere,
            &WindowEvent::Destroyed,
            &|| model.clone()
        ),
        Routed::Nobody
    );
    assert!(windows.is_open(Surface::Settings));
    assert!(cat.events.is_empty());

    // The cat's own window still gets its own events (its close quits the app, as before).
    let cat_id = cat.id;
    assert_eq!(
        route_event(
            &mut windows,
            Some(&mut cat),
            cat_id,
            &WindowEvent::Destroyed,
            &|| model.clone()
        ),
        Routed::Cat
    );
    assert_eq!(cat.events, [WindowEvent::Destroyed]);
    assert!(windows.is_open(Surface::Settings));
}

/// Opening a window raises it through the [`Raise`] seam, once; opening it again
/// while it is open raises the same window through the seam and makes no second one; a window
/// that couldn't be made raises nothing. The windows themselves are asked for nothing else.
/// And in the sources, winit's `focus_window` is called only by the Linux raise.
#[test]
fn opening_a_window_sends_no_key() {
    let calls = Calls::default();
    let mut windows = Windows::<FakeWindow>::new();
    let mut raise = Recorder::default();
    windows
        .open_or_raise(
            Surface::Settings,
            || Ok(FakeWindow::new(5, &calls)),
            &mut raise,
        )
        .unwrap();
    windows
        .open_or_raise(
            Surface::Settings,
            || -> Result<FakeWindow, UiError> { panic!("Settings made twice") },
            &mut raise,
        )
        .unwrap();
    assert_eq!(raise.raised, [WindowId::from(5), WindowId::from(5)]);
    assert!(calls.borrow().is_empty(), "{:?}", calls.borrow());

    let failed = windows.open_or_raise(
        Surface::Stats,
        || Err(UiError::new("no window")),
        &mut raise,
    );
    assert_eq!(failed.unwrap_err().to_string(), "no window");
    assert!(!windows.is_open(Surface::Stats));
    assert_eq!(raise.raised.len(), 2);

    // The sources: every `.focus_window()` call anywhere in the app is the Linux raise's (X11's
    // `_NET_ACTIVE_WINDOW`, no key injected).
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let stray = focus_calls_outside_linux(&src);
    assert!(
        stray.is_empty(),
        "focus_window outside the Linux raise: {stray:?}"
    );
}

/// The `.rs` files under `dir`, found at test time so a new file or a split can't leave one out.
fn rust_files(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = vec![];
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(rust_files(&path));
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    found.sort();
    found
}

/// The files under `dir` with a `.focus_window(` call whose nearest `#[cfg(` above is not the
/// `target_os = "linux"` one, as `file:offset`; and none at all if `dir` holds no source.
fn focus_calls_outside_linux(dir: &std::path::Path) -> Vec<String> {
    let files = rust_files(dir);
    assert!(!files.is_empty(), "no source under {}", dir.display());
    let mut stray = vec![];
    for file in files {
        let source = std::fs::read_to_string(&file).unwrap();
        for (at, _) in source.match_indices(".focus_window(") {
            let cfg = source[..at].rfind("#[cfg(").map(|i| &source[i..]);
            if !cfg.is_some_and(|c| c.starts_with("#[cfg(target_os = \"linux\")]")) {
                stray.push(format!("{}:{at}", file.display()));
            }
        }
    }
    stray
}

/// The focus guard looks in every file below `src/`, in a directory added later too: a call
/// outside the Linux cfg is found, one under it is not.
#[test]
fn focus_guard_scans_every_file_below_src() {
    let dir = std::env::temp_dir().join(format!("catav-focus-guard-{}", std::process::id()));
    let nested = dir.join("a/b");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(
        dir.join("lib.rs"),
        "#[cfg(target_os = \"linux\")]\nfn r(w: W) { w.focus_window(); }\n",
    )
    .unwrap();
    assert!(focus_calls_outside_linux(&dir).is_empty());
    std::fs::write(nested.join("new.rs"), "fn r(w: W) { w.focus_window(); }\n").unwrap();
    let stray = focus_calls_outside_linux(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(stray.len(), 1, "{stray:?}");
    assert!(stray[0].contains("new.rs"), "{stray:?}");
}

/// FW2: the paste chords egui-winit would read the clipboard for (Ctrl+V on the logical key, or
/// on the physical one where the layout has no Latin letter; Shift+Insert; the Paste key) are
/// told, and nothing else: typing, Ctrl+C, Ctrl+V's key on Dvorak (a K).
#[test]
fn paste_chords_are_told() {
    use catav_desktop::ui::host::is_paste;
    use egui::Modifiers;
    use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
    let ch = |s: &str| Key::Character(s.into());
    let code = PhysicalKey::Code;
    let ctrl = Modifiers::CTRL | Modifiers::COMMAND;
    let shift = Modifiers::SHIFT;
    let none = Modifiers::NONE;
    // Pasted: Ctrl+V on QWERTY and on a Cyrillic layout (the V key types "м"), Shift+Insert,
    // the Paste key, Ctrl+Shift+V.
    assert!(is_paste(ctrl, &ch("v"), code(KeyCode::KeyV)));
    assert!(is_paste(ctrl, &ch("V"), code(KeyCode::KeyV)));
    assert!(is_paste(ctrl, &ch("м"), code(KeyCode::KeyV)));
    assert!(is_paste(ctrl | shift, &ch("V"), code(KeyCode::KeyV)));
    assert!(is_paste(
        shift,
        &Key::Named(NamedKey::Insert),
        code(KeyCode::Insert)
    ));
    assert!(is_paste(
        none,
        &Key::Named(NamedKey::Paste),
        code(KeyCode::Paste)
    ));
    // Dvorak's V (on the period's key).
    assert!(is_paste(ctrl, &ch("v"), code(KeyCode::Period)));
    // Not: a V typed, Ctrl+C, Insert alone, Ctrl+V's key on Dvorak (a K), Alt+V.
    assert!(!is_paste(none, &ch("v"), code(KeyCode::KeyV)));
    assert!(!is_paste(shift, &ch("V"), code(KeyCode::KeyV)));
    assert!(!is_paste(ctrl, &ch("c"), code(KeyCode::KeyC)));
    assert!(!is_paste(
        none,
        &Key::Named(NamedKey::Insert),
        code(KeyCode::Insert)
    ));
    assert!(!is_paste(ctrl, &ch("k"), code(KeyCode::KeyV)));
    assert!(!is_paste(Modifiers::ALT, &ch("v"), code(KeyCode::KeyV)));
}

/// A window opens centred on the cat's display's work area, at its size in points times the
/// display's scale.
#[test]
fn a_window_opens_centred_on_the_cats_display() {
    let display = |scale| Display {
        id: 1,
        frame: ScreenRect::new(1920, 0, 2560, 1440),
        work: ScreenRect::new(1920, 0, 2560, 1400),
        scale,
        primary: false,
    };
    assert_eq!(centred(&display(1.0), (560.0, 480.0)), (1920 + 1000, 460));
    assert_eq!(centred(&display(2.0), (560.0, 480.0)), (1920 + 720, 220));
    // Larger than the work area: its top-left corner stays on the display.
    assert_eq!(centred(&display(2.0), (1600.0, 900.0)), (1920, 0));
}

/// Settings closed costs nothing: with no window open there is no egui context (no fonts, no
/// textures) and nothing is due, so the loop wakes only for the cat. Where there is a display
/// (Xvfb, Wine), a real Settings window is opened with a ▶ preview playing, painted and closed:
/// - while it is open it lives, its preview's frames are due, and it was raised through the seam;
/// - unfocused, then covered (the events the OS sends, routed as the app routes them), its
///   preview rests: no frame while it rests, and it plays on when the window is back (FW4);
/// - on Linux, Ctrl+V typed into it reads no clipboard (FW2: the X selection's owner, the test,
///   is asked nothing);
/// - minimized, the OS's raise (`OsRaise`: the tray's Settings… or a second launch while it is
///   open) brings it back (where a window manager takes the minimize: openbox, Wine);
/// - closed in the middle of the preview, nothing is left (no context, no pane, nothing due), and its late events (the X server's `Destroyed`) reach nobody.
#[test]
fn settings_closed_costs_nothing() {
    let windows = Windows::<UiWindow>::new();
    assert_eq!(windows.due(), None);
    assert_eq!(contexts_alive(), 0);
    assert!(!windows.is_open(Surface::Settings));
    real::round_trip();
}

mod real {
    use super::*;
    use catav_core::behavior::module::ModuleID;
    use catav_core::behavior::settings_storage::MemoryStorage;
    use catav_desktop::ui::host::OsRaise;
    use catav_desktop::ui::pane;
    use catav_desktop::ui::settings::SettingsView;
    use catav_shell::app::Desktop;
    use catav_shell::prefs::AppPrefs;

    /// The X clipboard's owner, for a test to see whether anyone reads it: a window of its own
    /// that holds the CLIPBOARD selection and counts the requests for its contents (answering
    /// none).
    #[cfg(target_os = "linux")]
    mod clipboard {
        use x11rb::connection::Connection;
        use x11rb::protocol::Event;
        use x11rb::protocol::xproto::{ConnectionExt as _, CreateWindowAux, WindowClass};
        use x11rb::rust_connection::RustConnection;

        pub struct Owner {
            conn: RustConnection,
            reads: usize,
        }

        impl Owner {
            /// The CLIPBOARD selection taken; `None` without an X server.
            pub fn take() -> Option<Owner> {
                let (conn, screen) = x11rb::connect(None).ok()?;
                let root = conn.setup().roots[screen].root;
                let window = conn.generate_id().ok()?;
                conn.create_window(
                    0,
                    window,
                    root,
                    0,
                    0,
                    1,
                    1,
                    0,
                    WindowClass::INPUT_ONLY,
                    0,
                    &CreateWindowAux::new(),
                )
                .ok()?;
                let clipboard = conn
                    .intern_atom(false, b"CLIPBOARD")
                    .ok()?
                    .reply()
                    .ok()?
                    .atom;
                conn.set_selection_owner(window, clipboard, x11rb::CURRENT_TIME)
                    .ok()?;
                let owner = conn
                    .get_selection_owner(clipboard)
                    .ok()?
                    .reply()
                    .ok()?
                    .owner;
                (owner == window).then_some(Owner { conn, reads: 0 })
            }

            /// How many times the clipboard's contents were asked for.
            pub fn reads(&mut self) -> usize {
                while let Ok(Some(event)) = self.conn.poll_for_event() {
                    if let Event::SelectionRequest(_) = event {
                        self.reads += 1;
                    }
                }
                self.reads
            }
        }
    }

    /// The app's model on the defaults: the Behavior tab's sections and all.
    fn model() -> Model {
        let desktop = Desktop::new();
        let modules = desktop.load_settings(&MemoryStorage::new());
        Model::new(&desktop, AppPrefs::desktop(), modules)
    }
    use std::time::Duration;
    use winit::application::ApplicationHandler;
    use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};

    /// For the window manager to map, minimize or restore the window.
    const SETTLE: Duration = Duration::from_millis(300);
    const PATIENCE: Duration = Duration::from_secs(2);
    /// For the server's late events after the window closed.
    const LATE: Duration = Duration::from_millis(500);
    /// For the preview's own frames to start, after egui's first passes (its scroll to the
    /// stage is animated, and an emulated debug build under Wine paints a pass slowly).
    const PLAY: Duration = Duration::from_secs(5);
    /// How long the preview is watched while it rests (at 20 to 30 fps, a dozen frames or more if
    /// it didn't), from its held frame on (the pass the event asked for comes first).
    const REST: Duration = Duration::from_millis(600);
    const HOLD: Duration = Duration::from_millis(100);
    /// For a clipboard read after Ctrl+V (a slow one holds the loop up to 4 s first).
    #[cfg(target_os = "linux")]
    const PASTE: Duration = Duration::from_millis(1500);

    /// Why the window's preview rests: the window lost the focus, or is covered.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Away {
        Unfocused,
        Covered,
    }

    impl Away {
        /// The OS's event that sends the window away, or back.
        fn event(self, away: bool) -> WindowEvent {
            match self {
                Away::Unfocused => WindowEvent::Focused(!away),
                Away::Covered => WindowEvent::Occluded(away),
            }
        }
    }

    /// Where the round trip is, and since when.
    #[derive(Clone, Copy, Default, PartialEq, Debug)]
    enum Step {
        #[default]
        Start,
        Opened(Instant),
        /// Away since then, the preview's frames then.
        Resting(Away, Instant, u64),
        /// Back since then, the preview's frames then.
        Back(Away, Instant, u64),
        /// The X focus asked for the window, for the Ctrl+V that follows.
        #[cfg(target_os = "linux")]
        Focusing(Instant),
        /// Ctrl+V typed into it.
        #[cfg(target_os = "linux")]
        Pasted(Instant),
        Minimizing(Instant),
        Raising(Instant),
        Closed(Instant),
        Done,
    }

    #[derive(Default)]
    struct App {
        windows: Windows<UiWindow>,
        raise: Recorder,
        step: Step,
        /// Whether `OsRaise` brought the minimized window back; `None`: nothing minimized it (no
        /// window manager).
        restored: Option<bool>,
        late: Vec<Routed>,
        /// The passes and the preview's frames (their damage only) painted before the window
        /// closed.
        passes: u64,
        pane_frames: u64,
        /// The preview's frames while the window was away, each way, and whether the window's
        /// pixels stayed the same; and whether it played on when back.
        rested: Vec<(Away, u64, bool)>,
        resumed: Vec<(Away, bool)>,
        /// The window's pixels once away.
        held: Option<Vec<u8>>,
        /// Linux: the clipboard's owner while Ctrl+V is typed; Ctrl held, and the Ctrl+V presses
        /// that reached the window; then those presses and the clipboard reads they made.
        #[cfg(target_os = "linux")]
        owner: Option<clipboard::Owner>,
        #[cfg(target_os = "linux")]
        ctrl: bool,
        #[cfg(target_os = "linux")]
        chords: usize,
        #[cfg(target_os = "linux")]
        paste: Option<(usize, usize)>,
    }

    impl App {
        fn window(&self) -> &UiWindow {
            self.windows.get(Surface::Settings).expect("Settings open")
        }

        fn frames(&self) -> u64 {
            self.window().counts().pane_frames
        }

        /// The OS's `event` for the window, routed as the app routes it.
        fn send(&mut self, event: WindowEvent) {
            let id = self.window().id();
            let routed = route_event(&mut self.windows, None, id, &event, &model);
            assert!(
                matches!(routed, Routed::Ui(Surface::Settings, _)),
                "{routed:?}"
            );
        }

        /// Linux: the clipboard taken, the window given the X focus, for Ctrl+V; else (no
        /// xdotool, no selection) straight on.
        #[cfg(target_os = "linux")]
        fn paste(&mut self, now: Instant) -> Instant {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let id = match self.window().window().window_handle().map(|h| h.as_raw()) {
                Ok(RawWindowHandle::Xlib(h)) => h.window.to_string(),
                Ok(RawWindowHandle::Xcb(h)) => h.window.get().to_string(),
                _ => "0".to_string(),
            };
            self.owner = clipboard::Owner::take();
            let focus = std::process::Command::new("xdotool")
                .args(["windowfocus", &id])
                .status();
            if self.owner.is_none() || !focus.is_ok_and(|s| s.success()) {
                eprintln!("no clipboard to own or no xdotool: Ctrl+V unchecked");
                self.owner = None;
                return self.minimize(now);
            }
            self.step = Step::Focusing(now);
            now + Duration::from_millis(50)
        }

        /// The window minimized (Settings… again comes next).
        fn minimize(&mut self, now: Instant) -> Instant {
            self.window().window().set_minimized(true);
            self.step = Step::Minimizing(now);
            now + Duration::from_millis(50)
        }

        fn close(&mut self, now: Instant) {
            let counts = self.window().counts();
            (self.passes, self.pane_frames) = (counts.passes, counts.pane_frames);
            self.windows.close(Surface::Settings);
            assert!(!self.windows.is_open(Surface::Settings));
            assert_eq!(contexts_alive(), 0);
            assert_eq!(self.windows.due(), None);
            assert_eq!(pane::alive(), 0);
            self.step = Step::Closed(now);
        }
    }

    impl ApplicationHandler for App {
        fn resumed(&mut self, event_loop: &ActiveEventLoop) {
            if self.step != Step::Start {
                return;
            }
            let model = model();
            self.windows
                .open_or_raise(
                    Surface::Settings,
                    || {
                        UiWindow::open(
                            event_loop,
                            Surface::Settings,
                            // In the middle of a ▶ preview.
                            Box::new(
                                SettingsView::new(Desktop::new(), None, "0.1.0")
                                    .previewing(ModuleID::REACTIONS),
                            ),
                            &model,
                            None,
                            Place::default(),
                        )
                    },
                    &mut self.raise,
                )
                .expect("a Settings window");
            assert!(self.windows.is_open(Surface::Settings));
            assert_eq!(contexts_alive(), 1);
            assert_eq!(pane::alive(), 1, "the preview plays");
            assert!(self.windows.due().is_some(), "the preview's frames are due");
            assert_eq!(self.raise.raised, [self.window().id()]);
            // The test is the window manager: the window has the focus (Xvfb alone gives none).
            self.send(WindowEvent::Focused(true));
            self.step = Step::Opened(Instant::now());
        }

        fn window_event(&mut self, _: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
            // The window's focus and cover are the test's (above): the server's own, which
            // depend on a window manager, aren't routed.
            if matches!(event, WindowEvent::Focused(_) | WindowEvent::Occluded(_)) {
                return;
            }
            // The Ctrl+V presses that reach the window, as winit gives them.
            #[cfg(target_os = "linux")]
            {
                use winit::event::ElementState;
                use winit::keyboard::{KeyCode, PhysicalKey};
                match &event {
                    WindowEvent::ModifiersChanged(m) => self.ctrl = m.state().control_key(),
                    WindowEvent::KeyboardInput { event: key, .. }
                        if self.ctrl
                            && key.state == ElementState::Pressed
                            && key.physical_key == PhysicalKey::Code(KeyCode::KeyV) =>
                    {
                        self.chords += 1;
                    }
                    _ => {}
                }
            }
            let mut cat = FakeCat {
                id: WindowId::from(u64::MAX),
                events: vec![],
            };
            let routed = route_event(&mut self.windows, Some(&mut cat), id, &event, &model);
            assert!(cat.events.is_empty());
            if matches!(self.step, Step::Closed(_) | Step::Done) {
                self.late.push(routed);
            }
        }

        fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
            let now = Instant::now();
            // As the app: what's due painted (the preview's frames, egui's passes).
            if self.windows.is_open(Surface::Settings) {
                self.windows.paint_if_due(now, &model);
            }
            let minimized = || self.window().window().is_minimized() == Some(true);
            let next = match self.step {
                Step::Start | Step::Done => return,
                // The preview's own frames come once egui's passes are over (its scroll to the
                // stage).
                Step::Opened(at)
                    if now >= at + SETTLE && (self.frames() >= 3 || now >= at + PLAY) =>
                {
                    // Another window takes the focus.
                    self.send(Away::Unfocused.event(true));
                    self.step = Step::Resting(Away::Unfocused, now, self.frames());
                    now + HOLD
                }
                Step::Resting(_, at, _) if self.held.is_none() && now >= at + HOLD => {
                    self.held = Some(self.window().screenshot().rgba);
                    at + HOLD + REST
                }
                Step::Resting(away, at, before) if now >= at + HOLD + REST => {
                    let same = self.held.take() == Some(self.window().screenshot().rgba);
                    self.rested.push((away, self.frames() - before, same));
                    self.send(away.event(false));
                    self.step = Step::Back(away, now, self.frames());
                    now + Duration::from_millis(50)
                }
                Step::Back(away, at, before) if self.frames() > before || now >= at + PLAY => {
                    self.resumed.push((away, self.frames() > before));
                    match away {
                        // Then another window covers it whole.
                        Away::Unfocused => {
                            self.send(Away::Covered.event(true));
                            self.step = Step::Resting(Away::Covered, now, self.frames());
                            now + HOLD
                        }
                        #[cfg(target_os = "linux")]
                        Away::Covered => self.paste(now),
                        #[cfg(not(target_os = "linux"))]
                        Away::Covered => self.minimize(now),
                    }
                }
                #[cfg(target_os = "linux")]
                Step::Focusing(_) if self.window().window().has_focus() => {
                    let _ = std::process::Command::new("xdotool")
                        .args(["key", "ctrl+v"])
                        .status();
                    self.step = Step::Pasted(now);
                    now + PASTE
                }
                #[cfg(target_os = "linux")]
                Step::Focusing(at) if now >= at + PATIENCE => {
                    eprintln!("the window never had the X focus: Ctrl+V unchecked");
                    self.owner = None;
                    self.minimize(now)
                }
                #[cfg(target_os = "linux")]
                Step::Pasted(at) if now >= at + PASTE => {
                    let reads = self.owner.take().map_or(0, |mut o| o.reads());
                    self.paste = Some((self.chords, reads));
                    self.minimize(now)
                }
                Step::Minimizing(_) if minimized() => {
                    // Settings… again (or a second launch) while it is minimized.
                    self.windows
                        .open_or_raise(
                            Surface::Settings,
                            || -> Result<UiWindow, UiError> { panic!("Settings made twice") },
                            &mut OsRaise,
                        )
                        .unwrap();
                    self.step = Step::Raising(now);
                    now + Duration::from_millis(50)
                }
                Step::Minimizing(at) if now >= at + PATIENCE => {
                    eprintln!("nothing minimized the window (no window manager): raise unchecked");
                    self.close(now);
                    now + LATE
                }
                Step::Raising(_) if !minimized() => {
                    self.restored = Some(true);
                    self.close(now);
                    now + LATE
                }
                Step::Raising(at) if now >= at + PATIENCE => {
                    self.restored = Some(false);
                    self.close(now);
                    now + LATE
                }
                Step::Closed(at) if now >= at + LATE => {
                    self.step = Step::Done;
                    event_loop.exit();
                    return;
                }
                Step::Opened(at) => (at + SETTLE).max(now + Duration::from_millis(50)),
                Step::Resting(_, at, _) if self.held.is_none() => at + HOLD,
                Step::Resting(_, at, _) => at + HOLD + REST,
                #[cfg(target_os = "linux")]
                Step::Pasted(at) => at + PASTE,
                #[cfg(target_os = "linux")]
                Step::Focusing(_) => now + Duration::from_millis(50),
                Step::Back(..) | Step::Minimizing(_) | Step::Raising(_) => {
                    now + Duration::from_millis(50)
                }
                Step::Closed(at) => at + LATE,
            };
            let next = self.windows.due().map_or(next, |due| next.min(due));
            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
        }
    }

    /// Opens, minimizes, raises and closes a real Settings window, if a display can be had.
    pub fn round_trip() {
        #[cfg(target_os = "linux")]
        if std::env::var_os("DISPLAY").is_none() {
            eprintln!("no display: the real window's round trip is skipped");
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
                eprintln!("no event loop ({e}): the real window's round trip is skipped");
                return;
            }
        };
        let mut app = App::default();
        event_loop.run_app(&mut app).expect("the loop");
        assert_eq!(app.step, Step::Done, "the round trip didn't finish");
        assert_ne!(
            app.restored,
            Some(false),
            "the OS's raise left the minimized Settings window minimized"
        );
        if app.restored == Some(true) {
            eprintln!("minimized, then raised back by OsRaise");
        }
        assert!(
            app.pane_frames > 0,
            "no preview frame was presented as its damage ({} passes)",
            app.passes
        );
        assert_eq!(
            app.rested,
            [(Away::Unfocused, 0, true), (Away::Covered, 0, true)],
            "the preview played on while its window was away (its frames, the same pixels)"
        );
        assert_eq!(
            app.resumed,
            [(Away::Unfocused, true), (Away::Covered, true)],
            "the preview didn't play on when its window was back"
        );
        #[cfg(target_os = "linux")]
        match app.paste {
            Some((chords, reads)) => {
                assert!(chords > 0, "Ctrl+V never reached the window");
                assert_eq!(reads, 0, "Ctrl+V in the window read the clipboard");
                eprintln!("Ctrl+V reached the window {chords} time(s), no clipboard read");
            }
            None => eprintln!("Ctrl+V unchecked"),
        }
        eprintln!(
            "{} preview frames presented as their damage, {} passes",
            app.pane_frames, app.passes
        );
        assert!(
            app.late.iter().all(|r| *r == Routed::Nobody),
            "{:?}",
            app.late
        );
        assert_eq!(contexts_alive(), 0);
    }
}

/// A recording in Settings ends when its window goes, by any path: the close button or the
/// window manager (`CloseRequested`, `Destroyed`) and the view's own `Action::Close`
/// (`Windows::close`). The loop asks `Shortcuts::must_stop` with the window's state after each.
#[test]
fn closing_settings_ends_recording() {
    use catav_desktop::hotkey::Shortcuts;
    let model = Model::default();
    let calls = Calls::default();
    let mut raise = Recorder::default();
    let mut recording = Shortcuts::default();
    for how in ["CloseRequested", "Destroyed", "Action::Close"] {
        let mut windows = Windows::<FakeWindow>::new();
        windows
            .open_or_raise(
                Surface::Settings,
                || Ok(FakeWindow::new(7, &calls)),
                &mut raise,
            )
            .unwrap();
        recording.set_recording(true);
        assert!(!recording.must_stop(windows.is_open(Surface::Settings), false));
        match how {
            "CloseRequested" => {
                route_event(
                    &mut windows,
                    None,
                    WindowId::from(7),
                    &WindowEvent::CloseRequested,
                    &|| model.clone(),
                );
            }
            "Destroyed" => {
                route_event(
                    &mut windows,
                    None,
                    WindowId::from(7),
                    &WindowEvent::Destroyed,
                    &|| model.clone(),
                );
            }
            _ => windows.close(Surface::Settings),
        }
        assert!(
            recording.must_stop(windows.is_open(Surface::Settings), false),
            "{how}"
        );
        recording.set_recording(false);
    }
}
