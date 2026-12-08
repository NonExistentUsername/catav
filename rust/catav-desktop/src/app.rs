//! The event loop and the cat's frames. winit runs the loop (`ControlFlow::WaitUntil` the next
//! frame or tick); each frame, at the desktop pacer's rate (idle 20, typing 30, asleep 10 fps):
//! 1. demo keys due (the probe's typing) go to the cat, and wake the pacer;
//! 2. the pointer is polled (Windows: also the click-through poll) and sent in canvas units;
//! 3. `CatDriver::step` steps the cat and says what changed;
//! 4. only that is redrawn into the frame (`render_region`) and presented.
//!
//! Every half second the senses tick ([`crate::senses`]), as the Mac's `pollActivity`: a sleep's
//! end (`MacSlept`), the idle time (`ActivityReport`), the local time; every 2 s the typing
//! speed's sample and the displays' look (the cat placed again if they changed); every 30 s the
//! statistics' save and bedtime. The tray's menu follows the cat at each tick.
//!
//! Keys ([`crate::keys`]) come as they are pressed: on Windows as Raw Input at the cat's window,
//! taken each loop turn; on Linux from the evdev reader thread, as the loop's user events. The
//! password watcher ([`crate::secure`]) and the lock watcher (Linux: [`crate::secure::lock`];
//! Windows: the session's lock notification) send their messages as user events too: a password
//! field taking the focus, or the session locking, lets go of the keys held in the cat and covers
//! its eyes, and their keys go no further. The key flow ([`KeyFlow`]) takes the keys and those
//! messages in their order, through the keyboard and the password gate to the statistics and the
//! cat; the loop wakes the pacer and saves what it says. So do the tray's commands and a second
//! launch's request for Settings ([`crate::instance`]).
//!
//! Catav's own windows (Settings; [`crate::ui`]) are windows of the same loop, made when opened
//! and dropped when closed: each window's events go to it by id, and the cat's presenter gets
//! only its own window's (a closed window's late `Destroyed` reaches nobody). They paint at the
//! loop's turn when input, egui or a playing cat pane asks, from a model of the cat's settings
//! made only then, and the loop's `WaitUntil` takes their next paint; with none open they cost
//! the loop nothing. What the person changes in them goes through [`Cat::apply`].
//!
//! The cat is the desktop's ([`Desktop`]): Ctrl shortcuts, its availability, pop-ups off,
//! Large, a random seed, fonts from the system over the bundled ones; its settings, preferences
//! and statistics from the config folder ([`Store`]); its corner from the anchor remembered for
//! its display ([`crate::place`]), stored when an Alt-drag ends.
//!
//! The probe (`--probe`) runs the same app on the defaults and its preset: nothing is read or
//! written, there is no single instance, and the person's keys, the password and lock watchers'
//! word and the senses' readings are read and counted but go no further than the count.

use crate::autostart::OsLoginItem;
use crate::flow::{Flowed, KeyFlow};
use crate::hit::{canvas_point, hit_region, takes_pointer};
use crate::hotkey::Shortcuts;
use crate::instance::{Listener, Request};
use crate::keys::linux::Message;
use crate::keys::{Keyboard, KeyboardAccess, Labeler, layout_of};
use crate::place::{Display, Keeper, Placing, display_of, gripped, position, target_display};
use crate::png::Shot;
use crate::present::{Presenter, Signal};
use crate::probe::{
    Command, CycleReading, PageTour, ProbeArgs, TYPING_INTERVAL, WARM_UP, cpu_time, cycles,
    energy_line, memory, probe_day,
};
use crate::secure::lock::LockMessage;
use crate::secure::{FocusMessage, KeyRoute, spawn_source};
use crate::senses::headphones::{availability, sound_server_found};
use crate::senses::time::local_day;
use crate::senses::{Reading, Senses};
use crate::store::{Store, config_dir};
use crate::tray::{Anchor, Tray, TrayCommand, TrayState};
use crate::ui::fonts::FontSource;
use crate::ui::host::{
    OsRaise, Place, Routed, UiWindow, Windows, popover_origin, route_event, system_theme,
};
use crate::ui::painter::Counts;
use crate::ui::settings::SettingsView;
use crate::ui::stats::StatsView;
use crate::ui::welcome::{self, WelcomeView};
use crate::ui::{Action, Model, ShortcutUi, StatsData, Surface};
use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::senses::stimulus::{DragBegan, DragEnded, NapRequested};
use catav_core::behavior::settings_storage::MemoryStorage;
use catav_core::input::key_event::ModifierSet;
use catav_core::keyboard::key_code::KeyCode;
use catav_core::keyboard::keyboard_geometry::PhysicalLayout;
use catav_core::modules::sleep::sleep_module::SleepModule;
use catav_draw::fonts::BundledFonts;
use catav_draw::raster::{Cache, Fonts, PixelRect, render_region};
use catav_shell::app::Desktop;
use catav_shell::demo::DemoTyper;
use catav_shell::driver::{CatDriver, FrameOut, Pointer, Viewport};
use catav_shell::form::{self, Change};
use catav_shell::pacer::{FramePacer, Policy};
use catav_shell::prefs::{AppPrefs, CatSize};
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tiny_skia::Pixmap;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents, EventLoop, EventLoopProxy};
use winit::window::WindowId;

#[cfg(windows)]
type OsPresenter = crate::present::windows::Win32Presenter;
#[cfg(target_os = "linux")]
type OsPresenter = crate::present::x11::X11Presenter;
#[cfg(windows)]
type OsTranslator = crate::keys::windows::WinTranslator;
#[cfg(target_os = "linux")]
type OsTranslator = crate::keys::linux::XkbTranslator;
#[cfg(windows)]
type OsLabels = crate::keys::windows::WinLabels;
#[cfg(target_os = "linux")]
type OsLabels = crate::keys::linux::XkbLabels;
#[cfg(windows)]
type OsFocus = crate::secure::windows::UiaFocus;
#[cfg(target_os = "linux")]
type OsFocus = crate::secure::linux::AtspiFocus;
/// Where keys wait for the loop's turn: Windows' Raw Input queue; none on Linux.
#[cfg(windows)]
type OsQueue = crate::flow::RawQueue<crate::keys::windows::Win32Input>;
#[cfg(target_os = "linux")]
type OsQueue = ();

/// A click on the tray icon this soon after the statistics window closed for losing the focus is
/// the click that did it: the window stays closed.
const REOPEN: Duration = Duration::from_millis(400);

/// The shortest gap between two typing-speed samples (the Mac's `sampleTyping`).
const WPM_SAMPLE: Duration = Duration::from_secs(5);

/// The loop's user events, from the threads that watch for it.
enum UserEvent {
    /// The Linux key reader's (Windows' keys come as Raw Input at the cat's window).
    #[cfg_attr(windows, allow(dead_code))]
    Keys(Message),
    /// The password watcher's.
    Password(FocusMessage),
    /// The Linux lock watcher's.
    #[cfg_attr(windows, allow(dead_code))]
    Lock(LockMessage),
    /// The tray's menu or icon: a command, the panel's XDG activation token for it (Linux), and
    /// where the icon was clicked.
    Tray(TrayCommand, Option<String>, Option<Anchor>),
    /// Windows' hide shortcut was pressed (`RegisterHotKey`; Linux's is matched in the key flow).
    #[cfg_attr(not(windows), allow(dead_code))]
    Hotkey,
    /// A second launch's.
    Instance(Request),
    /// Quit, the files saved (Linux: SIGTERM, SIGHUP, SIGINT).
    #[cfg_attr(windows, allow(dead_code))]
    Quit,
}

/// Runs the app until it quits (the tray, the window closed) or the probe is done. `instance`:
/// the single instance's listener, for the app (not the probe).
pub fn run(command: Command, instance: Option<Listener>) -> Result<(), String> {
    let probe = match command {
        Command::Probe(args) => Some(args),
        Command::Run | Command::Help => None,
    };
    let mut builder = EventLoop::<UserEvent>::with_user_event();
    #[cfg(target_os = "linux")]
    {
        use winit::platform::x11::EventLoopBuilderExtX11;
        builder.with_x11();
    }
    let event_loop = builder
        .build()
        .map_err(|e| format!("the event loop: {e}"))?;
    // No raw device events: on Linux they would wake the loop at every mouse move; on Windows
    // winit would register the keyboard for Raw Input, which is per process (the last
    // registration wins) and is the key reader's (Task 8).
    event_loop.listen_device_events(DeviceEvents::Never);
    let proxy = event_loop.create_proxy();
    // A second launch's requests from now on, before the cat's slow start: they wait in the loop
    // (or as `pending_show`) until there is a cat.
    if let Some(listener) = instance {
        let proxy = proxy.clone();
        let spawned =
            listener.spawn(move |request| proxy.send_event(UserEvent::Instance(request)).is_ok());
        if let Err(e) = spawned {
            eprintln!("catav-desktop: no thread for a second launch's requests: {e}");
        }
    }
    // Asked to end (log-out, `kill`, Ctrl+C): quit through the loop, the files saved.
    #[cfg(target_os = "linux")]
    {
        let proxy = proxy.clone();
        if let Err(e) = quit_signals::install(move || {
            let _ = proxy.send_event(UserEvent::Quit);
        }) {
            eprintln!("catav-desktop: no quit on signals ({e}); a kill loses the last 30 s");
        }
    }
    let mut app = App {
        probe,
        proxy,
        cat: None,
        pending_settings: false,
        windows: Windows::new(),
        theme: egui::Theme::Light,
        stats_closed: None,
        error: None,
    };
    let ran = event_loop.run_app(&mut app);
    // Saved even if the loop failed.
    if let Some(cat) = &mut app.cat {
        cat.save_all();
    }
    ran.map_err(|e| format!("the event loop: {e}"))?;
    app.error.map_or(Ok(()), Err)
}

/// Linux: SIGTERM, SIGHUP and SIGINT quit through the loop (the files saved) rather than end the
/// process at once. Their handler only writes a byte to a pipe (async-signal-safe); a thread
/// reading it calls `quit`. Each signal's handler is reset after its first delivery, so a second
/// one ends the app as before.
#[cfg(target_os = "linux")]
mod quit_signals {
    use std::io;
    use std::sync::atomic::{AtomicI32, Ordering};

    /// The pipe's write end, for the handler.
    static WRITE: AtomicI32 = AtomicI32::new(-1);

    extern "C" fn on_signal(_: libc::c_int) {
        let fd = WRITE.load(Ordering::Relaxed);
        if fd >= 0 {
            let byte = 1u8;
            // SAFETY: write(2) is async-signal-safe; one byte from our stack.
            let _ = unsafe { libc::write(fd, (&raw const byte).cast(), 1) };
        }
    }

    pub fn install(quit: impl Fn() + Send + 'static) -> io::Result<()> {
        let mut fds = [0; 2];
        // SAFETY: two descriptors written into our array.
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
            return Err(io::Error::last_os_error());
        }
        let read = fds[0];
        std::thread::Builder::new()
            .name("catav-signals".into())
            .spawn(move || {
                let mut byte = 0u8;
                loop {
                    // SAFETY: reads one byte into ours.
                    let n = unsafe { libc::read(read, (&raw mut byte).cast(), 1) };
                    if n == 1 {
                        quit();
                    } else if n < 0
                        && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted
                    {
                        continue;
                    } else {
                        return;
                    }
                }
            })?;
        WRITE.store(fds[1], Ordering::Relaxed);
        for signal in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
            // SAFETY: a zeroed sigaction with our handler, an empty mask and plain flags.
            unsafe {
                let mut action: libc::sigaction = std::mem::zeroed();
                action.sa_sigaction = on_signal as usize;
                action.sa_flags = libc::SA_RESETHAND | libc::SA_RESTART;
                libc::sigemptyset(&mut action.sa_mask);
                if libc::sigaction(signal, &action, std::ptr::null_mut()) != 0 {
                    return Err(io::Error::last_os_error());
                }
            }
        }
        Ok(())
    }
}

struct App {
    probe: Option<ProbeArgs>,
    /// For the watchers' threads to reach the loop.
    proxy: EventLoopProxy<UserEvent>,
    cat: Option<Cat>,
    /// A second launch asked for Settings before there was a cat.
    pending_settings: bool,
    /// Catav's windows while they are open.
    windows: Windows,
    /// Light or dark, as the system said when a window last opened.
    theme: egui::Theme,
    /// When the statistics window last closed for losing the focus: the click on the tray icon
    /// that took the focus away must not open it again.
    stats_closed: Option<Instant>,
    error: Option<String>,
}

impl App {
    /// What the windows show (made only for a window's pass or event); the statistics' figures
    /// only while that window is open.
    fn model(&self) -> Model {
        match &self.cat {
            Some(cat) => cat.model(self.theme, self.windows.is_open(Surface::Stats)),
            None => Model {
                theme: self.theme,
                ..Model::default()
            },
        }
    }

    /// Opens `surface`'s window (centred on the cat's display), or brings it to the front if it
    /// is open; `activation`: a tray click's XDG activation token. The statistics open next to
    /// the tray icon, at `anchor` (else at the top-right of the cat's display). Said on stderr
    /// if it can't.
    fn open(
        &mut self,
        event_loop: &ActiveEventLoop,
        surface: Surface,
        activation: Option<String>,
        anchor: Option<Anchor>,
    ) {
        let Some(cat) = &self.cat else {
            return;
        };
        self.theme = system_theme(event_loop);
        let model = match surface {
            Surface::Stats => cat.model(self.theme, true),
            _ => self.model(),
        };
        let view: Box<dyn crate::ui::View> = match surface {
            Surface::Settings => {
                let view = SettingsView::new(
                    cat.desktop.clone(),
                    Some(cat.fonts.clone()),
                    env!("CARGO_PKG_VERSION"),
                )
                .with_login(Box::new(OsLoginItem));
                // The probe's `--preview`.
                match cat.probe.as_ref().and_then(|p| p.args.preview) {
                    Some(module) => Box::new(view.previewing(module)),
                    None => Box::new(view),
                }
            }
            Surface::Stats => Box::new(StatsView::new(&model)),
            Surface::Welcome => Box::new(WelcomeView::new(
                cat.desktop.clone(),
                Some(cat.fonts.clone()),
            )),
        };
        let (near, fonts) = (cat.display(), cat.ui_font.clone());
        let at = (surface == Surface::Stats)
            .then(|| popover_origin(anchor, view.size(), cat.keeper.displays(), near.as_ref()))
            .flatten();
        let opened = self.windows.open_or_raise(
            surface,
            || {
                let place = Place {
                    near,
                    at,
                    activation,
                };
                UiWindow::open(event_loop, surface, view, &model, fonts, place)
            },
            &mut OsRaise,
        );
        if let Err(e) = opened {
            eprintln!("catav-desktop: no {} window: {e}", surface.name());
        }
    }

    /// The probe's window (`--open`), opened as the cat starts: its window's id, the time it
    /// took and the memory before and after, for the smoke run.
    fn probe_open(&mut self, event_loop: &ActiveEventLoop, surface: Surface) {
        let name = surface.name();
        println!("PROBE {name} opening, {}", memory_line());
        let started = Instant::now();
        self.open(event_loop, surface, None, None);
        match self.windows.get(surface) {
            Some(window) => println!(
                "PROBE {name} {}, opened in {:.0} ms, {}",
                window.describe(),
                started.elapsed().as_secs_f64() * 1000.0,
                memory_line()
            ),
            None => println!("PROBE {name} didn't open"),
        }
        let _ = std::io::stdout().flush();
    }
}

/// What a window's view asked for: carried out (a setting through [`Cat::apply`]). Opening
/// Settings and quitting come back to the loop as the tray's commands, as they are.
fn act(
    windows: &mut Windows,
    mut cat: Option<&mut Cat>,
    proxy: &EventLoopProxy<UserEvent>,
    surface: Surface,
    actions: Vec<Action>,
) {
    let now = Instant::now();
    for action in actions {
        match (action, &mut cat) {
            (Action::Close, _) => windows.close(surface),
            (Action::OpenSettings, _) => {
                windows.close(surface);
                let _ = proxy.send_event(UserEvent::Tray(TrayCommand::OpenSettings, None, None));
            }
            (Action::Quit, _) => {
                let _ = proxy.send_event(UserEvent::Tray(TrayCommand::Quit, None, None));
            }
            (Action::Change(change), Some(cat)) => cat.apply(change, now),
            (Action::ResetStats, Some(cat)) => cat.reset_stats(),
            (Action::Nap, Some(cat)) => cat.nap_now(now),
            (Action::Record(on), Some(cat)) => cat.record_shortcut(on),
            (_, None) => {}
        }
    }
}

/// The process's resident memory and threads, for the probe's lines.
fn memory_line() -> String {
    match memory() {
        Some((kb, threads)) => format!("rss {kb} KB, threads {threads}"),
        None => "rss unknown".to_string(),
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.cat.is_some() {
            return;
        }
        match Cat::new(event_loop, self.probe.clone(), &self.proxy) {
            Ok(mut cat) => {
                let settings = std::mem::take(&mut self.pending_settings);
                if settings {
                    cat.apply(Change::Visible(true), Instant::now());
                }
                let open = cat.probe.as_ref().and_then(|p| p.args.open);
                // The first run: until Start says it is done, the window shows at each launch
                // (the probe never shows it unasked).
                let first_run = welcome::due(&cat.prefs, cat.probe.is_some());
                self.cat = Some(cat);
                if first_run {
                    self.open(event_loop, Surface::Welcome, None, None);
                }
                if settings {
                    self.open(event_loop, Surface::Settings, None, None);
                }
                if let Some(surface) = open {
                    self.probe_open(event_loop, surface);
                }
            }
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, _: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        // Windows' setting changed while a window is open (X11 says nothing).
        if let WindowEvent::ThemeChanged(theme) = event {
            self.theme = match theme {
                winit::window::Theme::Dark => egui::Theme::Dark,
                winit::window::Theme::Light => egui::Theme::Light,
            };
        }
        let stats_open = self.windows.is_open(Surface::Stats);
        // The model is made only for a window's redraw, never for the other events.
        let (cat, theme) = (&self.cat, self.theme);
        let model = || match cat {
            Some(cat) => cat.model(theme, stats_open),
            None => Model {
                theme,
                ..Model::default()
            },
        };
        match route_event(&mut self.windows, None, id, &event, &model) {
            Routed::Ui(surface, actions) => act(
                &mut self.windows,
                self.cat.as_mut(),
                &self.proxy,
                surface,
                actions,
            ),
            // Windows' cat window isn't winit's: its messages go to its own window procedure.
            #[cfg(target_os = "linux")]
            Routed::Nobody => {
                use crate::ui::host::CatWindow;
                if let Some(cat) = self.cat.as_mut()
                    && cat.presenter.id() == id
                {
                    cat.presenter.window_event(&event);
                }
            }
            _ => {}
        }
        if stats_open && !self.windows.is_open(Surface::Stats) {
            self.stats_closed = Some(Instant::now());
        }
        // Settings lost the focus: a chord typed in another app mustn't become the shortcut.
        let blurred = matches!(event, WindowEvent::Focused(false))
            && self
                .windows
                .get(Surface::Settings)
                .is_some_and(|w| w.id() == id);
        let settings_open = self.windows.is_open(Surface::Settings);
        if let Some(cat) = self.cat.as_mut() {
            cat.end_recording_if_due(settings_open, blurred);
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        let Some(cat) = &mut self.cat else {
            match event {
                UserEvent::Instance(Request::Settings) => self.pending_settings = true,
                UserEvent::Quit => event_loop.exit(),
                _ => {}
            }
            return;
        };
        let now = Instant::now();
        match event {
            UserEvent::Keys(message) => {
                let (shown, access) = (cat.shortcut_ui(), cat.keys.access);
                cat.reader_message(message, now);
                // A chord the recorder took (or refused) shows in Settings without input to it.
                if cat.shortcut_ui() != shown {
                    self.windows.wake(Surface::Settings);
                }
                // The first-run window says what the keyboard reader can do, live.
                if cat.keys.access != access {
                    self.windows.wake(Surface::Welcome);
                }
            }
            UserEvent::Hotkey => cat.toggle_visible(now),
            UserEvent::Password(message) => cat.password_message(message, now),
            UserEvent::Lock(message) => cat.lock_message(message, now),
            UserEvent::Tray(TrayCommand::OpenSettings, activation, _) => {
                self.open(event_loop, Surface::Settings, activation, None);
            }
            UserEvent::Tray(TrayCommand::OpenStats, activation, anchor) => {
                // The click that took the focus from the open window is not a new one.
                let again = self
                    .stats_closed
                    .take()
                    .is_some_and(|at| now.duration_since(at) < REOPEN);
                if !again {
                    self.open(event_loop, Surface::Stats, activation, anchor);
                }
            }
            UserEvent::Tray(command, _, _) => {
                if !cat.tray_command(command, now) {
                    event_loop.exit();
                }
            }
            UserEvent::Instance(Request::Settings) => {
                cat.apply(Change::Visible(true), now);
                self.open(event_loop, Surface::Settings, None, None);
            }
            UserEvent::Quit => {
                cat.save_all();
                event_loop.exit();
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let theme = self.theme;
        let Some(cat) = &mut self.cat else {
            return;
        };
        let now = Instant::now();
        if !cat.take_signals(now) {
            event_loop.exit();
            return;
        }
        let keys_due = cat.take_keys(now);
        cat.tick(now);
        let showing = !cat.pacer.is_paused();
        let presented = (showing && now >= cat.next_frame).then(|| cat.frame(now));
        let mut wake = cat.senses.next();
        if showing {
            wake = wake.min(cat.next_frame);
        }
        if let Some(due) = keys_due {
            wake = wake.min(due);
        }
        if let Some(probe) = &mut cat.probe {
            probe.windows(now, &mut self.windows);
        }
        // Catav's windows: what's due painted (input since the last turn, egui's repaints, a
        // cat pane's frame; the model made only for a pass); their next paint wakes the loop.
        // None open: nothing.
        let stats = self.windows.is_open(Surface::Stats);
        let asked = self.windows.paint_if_due(now, &|| cat.model(theme, stats));
        for (surface, actions) in asked {
            act(&mut self.windows, Some(cat), &self.proxy, surface, actions);
        }
        // Settings closed (its own action, the probe's close): recording ends.
        cat.end_recording_if_due(self.windows.is_open(Surface::Settings), false);
        if let Some(due) = self.windows.due() {
            wake = wake.min(due);
        }
        if let Some(probe) = &mut cat.probe {
            probe.count(presented);
            match probe.tick(now, &mut cat.presenter, &mut cat.timing, &cat.keys) {
                Some(deadline) => wake = wake.min(deadline),
                None => {
                    event_loop.exit();
                    return;
                }
            }
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
    }
}

/// The cat on screen.
struct Cat {
    desktop: Desktop,
    /// The module settings the brain's config was made from.
    modules: ModuleSettings,
    prefs: AppPrefs,
    /// The config folder's files (none for the probe, or without a folder).
    store: Option<Store>,
    driver: CatDriver,
    pacer: FramePacer,
    presenter: OsPresenter,
    /// The frame the window shows: its pixels at the window's size.
    frame: Pixmap,
    cache: Cache,
    /// The cat's width in points (the Large size), and its window's display's scale.
    width: f64,
    scale: f64,
    viewport: Viewport,
    hit: [PixelRect; 2],
    /// The anchor, the displays as last looked at, and the window's moves.
    keeper: Keeper,
    /// The cat's clock starts with the window.
    start: Instant,
    next_frame: Instant,
    /// The pointer goes to the cat (not in the probe, as on the Mac).
    tracks_pointer: bool,
    grabbable: bool,
    /// When the frames' pointer poll last saw the person grip the cat (Alt and a button over it).
    gripped_at: Option<f64>,
    senses: Senses,
    /// The minute of the day at the last tick, for bedtime between the 30 s checks.
    local_minute: Option<i64>,
    tray: Option<Tray>,
    /// The system's UI face the cat's text draws with, for the windows' text.
    ui_font: Option<FontSource>,
    /// The cat's fonts, for the windows' cats (a ▶ preview, the Cat tab's).
    fonts: Arc<dyn Fonts + Send + Sync>,
    /// Keys reached the statistics since they were saved (every 30 s, and on quit).
    stats_dirty: bool,
    /// The last typing-speed sample.
    wpm_sampled: Option<Instant>,
    /// A save failed and said so (once).
    save_failed: bool,
    /// Where the frames' time goes (the probe reports it).
    timing: Timing,
    demo: Option<DemoTyper>,
    probe: Option<Probe>,
    keys: Keys,
    /// The hide shortcut's recorder and registration state.
    shortcuts: Shortcuts,
    /// Windows' registration of the hide shortcut.
    #[cfg(windows)]
    hotkey: Option<crate::hotkey::Hotkey>,
}

/// The keyboard: the OS's keys made into the cat's, the password gate before the statistics
/// and the cat, and what the tray shows.
struct Keys {
    /// The keyboard and the password and lock gate (the statistics, the keyboard's shape the cat
    /// has, whether password fields can be told), fed in order; the probe's only counts.
    flow: KeyFlow<OsTranslator>,
    /// Windows: Raw Input's records, waiting for the loop's turn.
    queue: OsQueue,
    /// `None` until the reader has looked (Linux).
    access: Option<KeyboardAccess>,
    /// The keycap labels in the person's layout, for the cat and Settings' cats.
    labels: Labeler<OsLabels>,
}

impl Cat {
    fn new(
        event_loop: &ActiveEventLoop,
        probe: Option<ProbeArgs>,
        proxy: &EventLoopProxy<UserEvent>,
    ) -> Result<Cat, String> {
        // Headphones are read through `pactl` on Linux: without it the feature is unavailable.
        let sound = sound_server_found();
        let desktop = Desktop::with_availability(availability(sound));
        // The person's files; the probe runs on the defaults and writes nothing.
        let mut store = match (&probe, config_dir()) {
            (None, Some(dir)) => match Store::open(&dir) {
                Ok(store) => Some(store),
                Err(e) => {
                    eprintln!("catav-desktop: the config folder: {e}; nothing will be kept");
                    None
                }
            },
            (None, None) => {
                eprintln!("catav-desktop: no config folder; nothing will be kept");
                None
            }
            (Some(_), _) => None,
        };
        let mut prefs = store
            .as_ref()
            .map_or(AppPrefs::desktop(), Store::load_prefs);
        let mut modules = match &store {
            Some(store) => store.load_settings(&desktop),
            None => desktop.load_settings(&MemoryStorage::new()),
        };
        if let Some(p) = &probe {
            p.preset.configure(&mut modules);
            prefs.cat_visible = true;
        }
        let stats = match &mut store {
            Some(store) => store.load_stats(&desktop),
            None => desktop.stats(),
        };
        let seed = random_seed();
        let (fonts, fonts_name, ui_font) = load_fonts();
        // An ISO keyboard learned in an earlier run: the cat starts with its shape.
        let layout = layout_of(&prefs);
        let mut driver = desktop.driver(&prefs, modules.clone(), layout, seed, Some(fonts.clone()));
        if probe.is_some() {
            driver.receive(&probe_day(), 0.0);
        }

        // The display the anchor (or the preference, or the primary) names, at its scale.
        #[cfg(windows)]
        let displays = OsPresenter::displays();
        #[cfg(target_os = "linux")]
        let displays = OsPresenter::start_displays(event_loop);
        let target = target_display(&displays, prefs.anchor.as_ref(), prefs.display_id).copied();
        let scale = target.map_or(1.0, |d| d.scale);
        let width = prefs.size.width();
        if !driver.set_width(width, scale) {
            return Err(format!("no cat at {width} pt and scale {scale}"));
        }
        let viewport = driver.viewport().ok_or("no pixels for the cat")?;
        let size = (viewport.width, viewport.height);
        let at = target.map_or((0, 0), |d| position(&d, prefs.anchor.as_ref(), size));
        let visible = prefs.cat_visible;
        #[cfg(windows)]
        let mut presenter = {
            let _ = event_loop;
            OsPresenter::new(size, at)?
        };
        #[cfg(target_os = "linux")]
        let mut presenter = OsPresenter::new(event_loop, size, at, visible)?;
        let hit = hit_region(&viewport);
        presenter.set_hit_region(&hit);
        let frame = Pixmap::new(size.0, size.1).ok_or("no pixels for the cat")?;

        // The keyboard: Raw Input at the cat's window; the evdev reader thread.
        #[cfg(windows)]
        let access = {
            Some(match crate::keys::windows::register(presenter.hwnd()) {
                Ok(()) => KeyboardAccess::Ok,
                Err(_) => KeyboardAccess::Denied,
            })
        };
        #[cfg(target_os = "linux")]
        let access = {
            let proxy = proxy.clone();
            let reader = crate::keys::linux::spawn_reader(
                crate::keys::linux::INPUT_DIR.into(),
                move |message| proxy.send_event(UserEvent::Keys(message)).is_ok(),
            );
            reader.is_err().then_some(KeyboardAccess::Denied)
        };
        let route = KeyRoute::new(stats, layout);
        // Windows: the watcher's word overtakes the input still pending (`crate::flow`), so the
        // gate opens late after a field.
        #[cfg(windows)]
        let route = route.with_exit_hold(crate::secure::EXIT_HOLD);
        // The password watcher: its own thread, as long as the loop takes its messages. If the
        // thread can't start, `spawn_source` says so on stderr and sends "not detectable".
        let _ = {
            let proxy = proxy.clone();
            spawn_source(OsFocus::new(), move |message| {
                proxy.send_event(UserEvent::Password(message)).is_ok()
            })
        };
        // The lock watcher (Linux; Windows' lock comes with the session's notifications).
        #[cfg(target_os = "linux")]
        {
            let proxy = proxy.clone();
            let watcher = crate::secure::lock::LogindLock::new();
            let spawned = crate::secure::lock::spawn_lock(watcher, move |message| {
                proxy.send_event(UserEvent::Lock(message)).is_ok()
            });
            if let Err(e) = spawned {
                eprintln!("catav-desktop: no thread for the lock screen's watcher: {e}");
            }
        }
        let keyboard = Keyboard::new(OsTranslator::new(), layout);
        let keys = Keys {
            flow: match probe {
                None => KeyFlow::new(keyboard, route),
                Some(_) => KeyFlow::counting(keyboard, route),
            },
            #[cfg(windows)]
            queue: crate::flow::RawQueue::new(crate::keys::windows::Win32Input),
            #[cfg(target_os = "linux")]
            queue: (),
            access,
            labels: Labeler::new(OsLabels::new()),
        };

        // Windows registers the hide shortcut with the OS (the probe's cat has none).
        #[cfg(windows)]
        let hotkey = match probe {
            Some(_) => None,
            None => {
                let proxy = proxy.clone();
                crate::hotkey::Hotkey::new(move || {
                    let _ = proxy.send_event(UserEvent::Hotkey);
                })
                .map_err(|e| eprintln!("catav-desktop: no hide shortcut: {e}"))
                .ok()
            }
        };

        let start = Instant::now();
        let demo = probe
            .as_ref()
            .and_then(|p| p.preset.typing_text())
            .map(|text| {
                let mut demo = DemoTyper::new(seed);
                demo.set_key_interval(TYPING_INTERVAL..=TYPING_INTERVAL);
                demo.set_text(Some(&text), 0.0);
                demo
            });
        let probe = probe.map(|args| {
            println!(
                "PROBE {} {}, {}x{} px at {} %, fonts {fonts_name}",
                args.preset.name(),
                presenter.describe(),
                size.0,
                size.1,
                (scale * 100.0).round()
            );
            let _ = std::io::stdout().flush();
            Probe::new(args, start)
        });
        let mut cat = Cat {
            desktop,
            modules,
            prefs,
            store,
            driver,
            pacer: FramePacer::new(Policy::Desktop),
            presenter,
            frame,
            cache: Cache::new(),
            width,
            scale,
            viewport,
            hit,
            keeper: Keeper::new(prefs.anchor, prefs.display_id, displays),
            start,
            next_frame: start,
            tracks_pointer: probe.is_none(),
            grabbable: false,
            gripped_at: None,
            senses: Senses::new(start, sound),
            local_minute: None,
            tray: None,
            ui_font,
            fonts,
            stats_dirty: false,
            wpm_sampled: None,
            save_failed: false,
            timing: Timing::default(),
            demo,
            probe,
            keys,
            shortcuts: Shortcuts::default(),
            #[cfg(windows)]
            hotkey,
        };
        cat.sync_shortcut();
        // The tray, on this thread (Windows: its window's messages are winit's loop's).
        let tray = {
            let proxy = proxy.clone();
            Tray::new(&cat.tray_state(), move |command, activation, anchor| {
                let _ = proxy.send_event(UserEvent::Tray(command, activation, anchor));
            })
        };
        let said = match tray {
            Ok(tray) => {
                cat.tray = Some(tray);
                "up".to_string()
            }
            Err(e) => {
                eprintln!("catav-desktop: no tray ({e}); launch the app again to show the cat");
                format!("none ({e})")
            }
        };
        if let Some(probe) = &mut cat.probe {
            probe.tray = said;
        }
        cat.relabel(start, false);
        if !visible {
            // No purr to stop: the desktop has no sound yet.
            let _ = cat.driver.set_paused(true);
            cat.pacer.set_paused(true);
        }
        // The window's own display, should its scale differ from the one it was sized for: the
        // window takes its size, then its corner for that size.
        let actual = cat.presenter.scale();
        if cat.relayout(actual, start) {
            cat.replace();
        }
        Ok(cat)
    }

    /// What the windows show, in `theme`: the cat's settings, what the keyboard and password
    /// watchers can do, the time zone; the statistics' figures if `stats`.
    fn model(&self, theme: egui::Theme, stats: bool) -> Model {
        Model {
            theme,
            keyboard: self.keys.access,
            rule_installed: crate::ui::settings::privacy::rule_installed(),
            detection: self.keys.flow.route().detection(),
            zone: self.senses.zone().map(str::to_string),
            labels: self.keys.labels.current(),
            shortcut: self.shortcut_ui(),
            stats: stats.then(|| self.stats_data(Instant::now())),
            ..Model::new(&self.desktop, self.prefs, self.modules.clone())
        }
    }

    /// The statistics window's figures at `now`.
    fn stats_data(&self, now: Instant) -> StatsData {
        let route = self.keys.flow.route();
        StatsData {
            status: self.driver.session().status_text().to_string(),
            report: route.stats().report(local_day()),
            wpm: route.stats().wpm(self.time(now)),
            gated: route.is_focused(),
        }
    }

    /// The cat's time at `now`.
    fn time(&self, now: Instant) -> f64 {
        now.duration_since(self.start).as_secs_f64()
    }

    /// The display the cat's window is on (else the one its anchor names).
    fn display(&self) -> Option<Display> {
        let on = self
            .presenter
            .frame()
            .and_then(|frame| display_of(self.keeper.displays(), frame));
        on.or_else(|| self.keeper.target()).copied()
    }

    /// One frame at `now`, and when the next one is due; whether it was presented.
    fn frame(&mut self, now: Instant) -> bool {
        let t = self.time(now);
        if let Some(demo) = &mut self.demo
            && demo.press_due(t, &mut self.driver) > 0
        {
            self.pacer.on_key();
        }
        let t0 = Instant::now();
        let pointer = self.pointer(t);
        let t1 = Instant::now();
        let step = self.driver.step(t, pointer);
        self.pacer.on_frame(step.info.frame_rate);
        let presented = matches!(step.out, FrameOut::Damage(_));
        let t2 = Instant::now();
        let mut t3 = t2;
        if let FrameOut::Damage(damage) = &step.out {
            render_region(
                self.driver.display_list(),
                &mut self.frame,
                self.viewport.base,
                self.driver.fonts(),
                &mut self.cache,
                damage,
            );
            t3 = Instant::now();
            self.presenter.present(&self.frame, damage);
        }
        let t4 = Instant::now();
        self.timing.add([t1 - t0, t2 - t1, t3 - t2, t4 - t3]);
        let period = Duration::from_secs_f64(1.0 / f64::from(self.pacer.fps()));
        self.next_frame += period;
        if self.next_frame <= now {
            // Late (the loop was busy, or the machine slept): no burst of frames to catch up.
            self.next_frame = now + period;
        }
        presented
    }

    /// The pointer for the cat, in canvas units; the cat anticipates a grab while Alt is held
    /// over its head or back, or while it is dragged.
    fn pointer(&mut self, t: f64) -> Pointer {
        let state = self.presenter.pointer();
        let over = state.is_some_and(|p| p.alt && takes_pointer(&self.hit, p.x, p.y));
        // The person grips the cat (a window manager taking Alt-drag moves it then).
        if over && state.is_some_and(|p| p.button) {
            self.gripped_at = Some(t);
        }
        let grabbable = over || self.keeper.being_moved();
        if grabbable != self.grabbable {
            self.grabbable = grabbable;
            self.driver.set_grabbable(grabbable);
        }
        match state {
            _ if !self.tracks_pointer => Pointer::Untracked,
            Some(p) => Pointer::At(canvas_point(&self.viewport, p.x, p.y)),
            None => Pointer::Away,
        }
    }

    /// What happened to the window since the last frame. False when it closed.
    fn take_signals(&mut self, now: Instant) -> bool {
        let t = self.time(now);
        for signal in self.presenter.signals() {
            match signal {
                Signal::DragBegan => {
                    self.keeper.drag_began();
                    self.driver.receive(&DragBegan, t);
                }
                Signal::DragEnded => {
                    self.driver.receive(&DragEnded, t);
                    self.put_down(t);
                }
                Signal::Scale(scale) => {
                    // Mid-drag the presenter rescales the grip; the corner waits for the drop.
                    if self.relayout(scale, now) && !self.keeper.being_moved() {
                        self.replace();
                    }
                }
                Signal::Moved { button, alt } => {
                    let gripped = gripped(button, alt, self.gripped_at, t);
                    self.keeper.moved(t, gripped);
                }
                Signal::Exposed => {
                    self.driver.invalidate();
                    self.next_frame = now;
                }
                Signal::EndSession => self.save_all(),
                Signal::Closed => return false,
            }
        }
        true
    }

    /// The half-second tick at `now`, if one is due: the senses to the cat (the probe only reads
    /// them), the timers, the tray.
    fn tick(&mut self, now: Instant) {
        let Some(reading) = self.senses.tick(now) else {
            return;
        };
        if let Some(probe) = &mut self.probe {
            probe.sensed(&reading);
            // The polled senses' work as the app does it (the battery's read), unsent.
            let _ = self.senses.poll(&self.modules, !self.pacer.is_paused());
            return;
        }
        let t = self.time(now);
        if let Some(local) = &reading.local_time {
            self.local_minute = Some((local.seconds_into_day / 60.0).floor() as i64);
        }
        if let Some(slept) = reading.slept {
            self.driver.receive(&slept, t);
        }
        self.driver.receive(&reading.activity, t);
        if let Some(local) = &reading.local_time {
            self.driver.receive(local, t);
        }
        if let Some(headphones) = &reading.headphones {
            self.driver.receive(headphones, t);
        }
        self.poll_senses(t);
        // The keycaps follow the layout (asked of the OS on the 2 s tick), and a relabel that
        // waited for the password gate is made once it opens.
        self.relabel(now, reading.due.every_2s);
        if reading.due.every_2s {
            self.sample_typing(now, t);
            self.check_displays(t);
        }
        // The person's move through the window manager put down once it rests; the window
        // manager's own moves undone.
        match self
            .keeper
            .tick(t, (self.viewport.width, self.viewport.height))
        {
            Placing::Stay => {}
            Placing::MoveTo(x, y) => self.move_window(x, y),
            Placing::PutDown => self.put_down(t),
        }
        if reading.due.every_30s {
            self.update_bedtime();
            self.save_stats();
        }
        self.update_tray();
    }

    /// The polled senses (the battery) at the cat's time `t`, for the settings as they are: on
    /// each tick, and when a setting changed.
    fn poll_senses(&mut self, t: f64) {
        let on_screen = !self.pacer.is_paused();
        for stimulus in self.senses.poll(&self.modules, on_screen) {
            self.driver.receive(&*stimulus, t);
        }
    }

    /// The typing speed's sample for the statistics, at most every 5 s (`sampleTyping`).
    fn sample_typing(&mut self, now: Instant, t: f64) {
        if self
            .wpm_sampled
            .is_some_and(|at| now.duration_since(at) < WPM_SAMPLE)
        {
            return;
        }
        if let Some(wpm) = self.keys.flow.route().stats().wpm(t) {
            let route = self.keys.flow.route_mut();
            route.stats_mut().record_wpm(wpm, local_day());
            self.wpm_sampled = Some(now);
            self.stats_dirty = true;
        }
    }

    /// The displays again at the cat's time `t`: if they changed (one plugged in or out, a
    /// resolution, a scale, the taskbar), the cat is placed again from its anchor.
    fn check_displays(&mut self, t: f64) {
        let displays = self.presenter.displays();
        if self.keeper.set_displays(displays, t) && !self.keeper.being_moved() {
            self.replace();
        }
    }

    /// The window to where its anchor (or the default corner) puts it, for the size it has.
    fn replace(&mut self) {
        if let Some((x, y)) = self
            .keeper
            .position((self.viewport.width, self.viewport.height))
        {
            self.move_window(x, y);
        }
    }

    /// The window's top-left to (`x`, `y`), unless it is there.
    fn move_window(&mut self, x: i32, y: i32) {
        if self.presenter.frame().map(|f| (f.x, f.y)) != Some((x, y)) {
            self.presenter.move_to(x, y);
        }
    }

    /// The person put the cat down at the cat's time `t` (an Alt-drag's end, or their move
    /// through the window manager): kept inside its display's work area, and its anchor
    /// remembered.
    fn put_down(&mut self, t: f64) {
        let Some(frame) = self.presenter.frame() else {
            return;
        };
        self.keeper.set_displays(self.presenter.displays(), t);
        let Some(kept) = self.keeper.put_down(frame) else {
            return;
        };
        if kept != frame {
            self.presenter.move_to(kept.x, kept.y);
        }
        if self.probe.is_some() {
            return;
        }
        self.prefs.anchor = self.keeper.anchor();
        self.prefs.display_id = self.keeper.preferred();
        self.save_prefs();
    }

    /// The keys waiting for the loop's turn (Windows' Raw Input; none on Linux), through the
    /// key flow. When the loop must wake for them.
    fn take_keys(&mut self, now: Instant) -> Option<Instant> {
        let t = self.time(now);
        let flowed = self
            .keys
            .flow
            .turn(&mut self.keys.queue, t, &mut self.driver, local_day);
        self.flowed(flowed, now)
    }

    /// A message from the Linux key reader.
    fn reader_message(&mut self, message: Message, now: Instant) {
        match message {
            Message::Key { code, value } => {
                #[cfg(target_os = "linux")]
                if let Some(press) = crate::keys::linux::press(value) {
                    let t = self.time(now);
                    let flowed = self
                        .keys
                        .flow
                        .key(code, press, t, &mut self.driver, local_day);
                    self.flowed(flowed, now);
                }
                #[cfg(not(target_os = "linux"))]
                let _ = (code, value, now);
            }
            Message::Access(access) => {
                self.keys.access = Some(access);
                self.update_tray();
            }
            Message::Locks { caps, num } => {
                #[cfg(target_os = "linux")]
                self.keys
                    .flow
                    .keyboard_mut()
                    .translator_mut()
                    .set_locks(caps, num);
                #[cfg(not(target_os = "linux"))]
                let _ = (caps, num);
            }
        }
    }

    /// A message from the password watcher, through the key flow: a field taking the focus lets
    /// go of the keys held in the cat and covers its eyes, and the frame comes now. The probe's
    /// cat isn't told: the change is only counted.
    fn password_message(&mut self, message: FocusMessage, now: Instant) {
        let t = self.time(now);
        let flowed = self.keys.flow.focus_message(
            message,
            &mut self.keys.queue,
            t,
            &mut self.driver,
            local_day,
        );
        self.flowed(flowed, now);
        self.relabel(now, false);
        if self.probe.is_none() {
            self.update_tray();
        }
    }

    /// A message from the Linux lock watcher, through the key flow: the session locked shuts the
    /// password gate (the held keys let go, the eyes covered) until it unlocks. The probe's cat
    /// isn't told.
    fn lock_message(&mut self, message: LockMessage, now: Instant) {
        let LockMessage::Locked(on) = message else {
            return;
        };
        let t = self.time(now);
        let flowed =
            self.keys
                .flow
                .lock_message(on, &mut self.keys.queue, t, &mut self.driver, local_day);
        self.flowed(flowed, now);
        self.relabel(now, false);
    }

    /// The keycap labels, made again if they are due: at the start, when the OS says the layout
    /// changed (`tick`: the 2 s tick, which asks it), when the keyboard's shape did, or when the
    /// password gate has opened on a change it held back. Nothing is made while the gate is shut
    /// ([`Labeler::refresh`]). The cat and Settings' cats (through the model) take them.
    fn relabel(&mut self, now: Instant, tick: bool) {
        let gated = self.keys.flow.route().is_focused();
        let layout = layout_of(&self.prefs);
        if let Some(labels) = self.keys.labels.refresh(layout, gated, tick) {
            self.driver.set_labels((*labels).clone());
            self.driver.invalidate();
            self.next_frame = self.next_frame.min(now);
        }
        // Windows' hide shortcut is registered for the key the layout has there.
        if self.keys.labels.layout_changed() {
            self.sync_shortcut();
        }
    }

    /// What the key flow did: the keyboard's use to the senses; keys that reached the cat wake
    /// the pacer (so the paw doesn't wait for a slow frame) and leave the statistics to save; a
    /// change to the cat draws the next frame now. When the loop must wake for the keys.
    fn flowed(&mut self, flowed: Flowed, now: Instant) -> Option<Instant> {
        if flowed.pressed {
            self.senses.key(now);
        }
        if flowed.reached > 0 {
            self.stats_dirty = true;
            if self.pacer.on_key().is_some() {
                self.next_frame = self.next_frame.min(now);
            }
        }
        if flowed.hotkey {
            self.toggle_visible(now);
        }
        if let Some((held, code)) = flowed.chord {
            self.recorded(held, code, now);
        }
        if flowed.redraw {
            self.next_frame = self.next_frame.min(now);
            // An ISO keyboard, learned from a key only it has: remembered.
            if self.keys.flow.keyboard().layout() == PhysicalLayout::PcIso
                && !self.prefs.iso_keyboard
                && self.probe.is_none()
            {
                self.apply(Change::IsoKeyboard, now);
            }
        }
        flowed
            .wake
            .map(|due| self.start + Duration::from_secs_f64(due))
    }

    /// The window is on a display of another `scale`: the frame, the hit region and the window
    /// take its size, and the next frame, drawn whole, comes now. Whether anything changed.
    fn relayout(&mut self, scale: f64, now: Instant) -> bool {
        self.resize(self.width, scale, now)
    }

    /// The cat at `width` points on a display of `scale`, in the frame, the hit region and the
    /// window; the next frame, drawn whole, comes now. Whether anything changed.
    fn resize(&mut self, width: f64, scale: f64, now: Instant) -> bool {
        if (width, scale) == (self.width, self.scale) || !self.driver.set_width(width, scale) {
            return false;
        }
        let Some(viewport) = self.driver.viewport() else {
            return false;
        };
        let Some(frame) = Pixmap::new(viewport.width, viewport.height) else {
            return false;
        };
        self.width = width;
        self.scale = scale;
        self.viewport = viewport;
        self.frame = frame;
        self.driver.invalidate();
        self.hit = hit_region(&viewport);
        self.presenter.set_hit_region(&self.hit);
        self.next_frame = now;
        true
    }

    /// A command from the tray. False to quit (the files saved first).
    fn tray_command(&mut self, command: TrayCommand, now: Instant) -> bool {
        match command {
            TrayCommand::ToggleVisible => self.toggle_visible(now),
            TrayCommand::NapNow => self.nap_now(now),
            TrayCommand::TogglePause => {
                self.apply(Change::Paused(!self.prefs.mirroring_paused), now)
            }
            TrayCommand::Quit => {
                self.save_all();
                return false;
            }
            // The app's (they open a window).
            TrayCommand::OpenSettings | TrayCommand::OpenStats => {}
        }
        true
    }

    /// Nap Now: the cat sleeps until a key or a stroke (the Mac's `napNow`); not while hidden.
    fn nap_now(&mut self, now: Instant) {
        if self.prefs.cat_visible {
            let t = self.time(now);
            self.driver.receive(&NapRequested, t);
            self.next_frame = self.next_frame.min(now);
        }
    }

    /// Makes `change` ([`form::apply`]) and does what it takes: the brain's config, the theme,
    /// the pop-ups, the size, bedtime, the keyboard's shape, showing or hiding the cat, the
    /// senses; then the files and the tray. Every control in Settings, the tray and the cat's own
    /// learning come through here.
    fn apply(&mut self, change: Change, now: Instant) {
        let e = form::apply(&self.desktop, &mut self.prefs, &mut self.modules, &change);
        if e.config {
            let config = self.desktop.brain_config(&self.prefs, self.modules.clone());
            self.driver.set_config(config);
        }
        if e.theme {
            self.driver.set_theme(self.prefs.theme);
            self.driver.invalidate();
            self.next_frame = self.next_frame.min(now);
        }
        if e.popups {
            self.driver.set_show_popups(self.prefs.show_key_popups);
        }
        if e.size {
            self.set_size(self.prefs.size, now);
        }
        if e.bedtime {
            self.update_bedtime();
        }
        if e.layout {
            self.driver.set_physical_layout(layout_of(&self.prefs));
            self.driver.invalidate();
            self.next_frame = self.next_frame.min(now);
            // The other shape has its own keys: the labels are made for it.
            self.relabel(now, false);
            self.sync_shortcut();
        }
        if e.shortcut {
            self.sync_shortcut();
        }
        if let Some(on) = e.visible {
            self.set_visible(on, now);
        }
        if e.senses {
            self.senses.tick_soon(now);
            if self.probe.is_none() {
                let t = self.time(now);
                self.poll_senses(t);
            }
        }
        if self.probe.is_none() {
            if e.save_prefs {
                self.save_prefs();
            }
            if e.save_settings {
                self.save_settings();
            }
        }
        self.update_tray();
    }

    /// Shows the cat if it is hidden, hides it if it shows (the hide shortcut).
    fn toggle_visible(&mut self, now: Instant) {
        self.apply(Change::Visible(!self.prefs.cat_visible), now);
    }

    /// What Settings' recorder shows.
    fn shortcut_ui(&self) -> ShortcutUi {
        ShortcutUi {
            recording: self.shortcuts.recording(),
            note: self.shortcuts.note(),
        }
    }

    /// The saved hide shortcut, in force: matched by the key flow (Linux) or registered with
    /// Windows, and none while a new one is recorded (nor in the probe).
    fn sync_shortcut(&mut self) {
        let active = match self.probe {
            Some(_) => None,
            None => self.shortcuts.active(self.prefs.hide_shortcut),
        };
        #[cfg(target_os = "linux")]
        self.keys.flow.set_shortcut(active);
        #[cfg(windows)]
        if let Some(hotkey) = &mut self.hotkey {
            let registered = hotkey.set(active, self.keys.flow.keyboard().layout());
            self.shortcuts.registered(registered);
        }
        #[cfg(not(any(windows, target_os = "linux")))]
        let _ = active;
    }

    /// Settings' Record (or Cancel): the next chord the keys make is the new shortcut, and the
    /// saved one is off meanwhile.
    fn record_shortcut(&mut self, on: bool) {
        self.shortcuts.set_recording(on);
        self.keys.flow.set_recording(on);
        self.sync_shortcut();
    }

    /// Ends recording if Settings is gone or lost the focus ([`Shortcuts::must_stop`]): the saved
    /// shortcut is put back.
    fn end_recording_if_due(&mut self, settings_open: bool, blurred: bool) {
        if self.shortcuts.must_stop(settings_open, blurred) {
            self.record_shortcut(false);
        }
    }

    /// A chord from the keys that reached the cat while recording: the new shortcut if it is
    /// one, through [`Cat::apply`] like every change.
    fn recorded(&mut self, held: ModifierSet, code: KeyCode, now: Instant) {
        let chosen = self.shortcuts.chord(held, code);
        self.keys.flow.set_recording(self.shortcuts.recording());
        match chosen {
            Some(shortcut) => self.apply(Change::HideShortcut(Some(shortcut)), now),
            None => self.sync_shortcut(),
        }
    }

    /// The cat at `size`: its window and frame at that width, kept in its corner.
    fn set_size(&mut self, size: CatSize, now: Instant) {
        if self.resize(size.width(), self.scale, now) {
            self.replace();
        }
    }

    /// Whether it's bedtime at the last tick's minute, the cat told (it hears only a change).
    fn update_bedtime(&mut self) {
        if let Some(minute) = self.local_minute {
            self.driver
                .set_bedtime(SleepModule::is_bedtime(&self.modules, minute));
        }
    }

    /// Shows or hides the cat (Show Cat; a second launch shows it). Hidden, it is paused: no
    /// frames, keys only count as activity (`CatDriver::set_paused`). Shown again, it is placed
    /// from its anchor and drawn whole at once. The preference is [`Cat::apply`]'s.
    fn set_visible(&mut self, on: bool, now: Instant) {
        if self.pacer.is_paused() != on {
            return;
        }
        // No purr to stop: the desktop has no sound yet.
        let _ = self.driver.set_paused(!on);
        self.pacer.set_paused(!on);
        self.presenter.set_visible(on);
        if on {
            self.keeper.shown(self.time(now));
            self.driver.invalidate();
            self.next_frame = now;
            self.replace();
        }
    }

    /// What the tray shows now.
    fn tray_state(&self) -> TrayState {
        TrayState {
            status: self.driver.session().status_text().to_string(),
            visible: self.prefs.cat_visible,
            paused: self.prefs.mirroring_paused,
            keyboard: self.keys.access,
            detection: self.keys.flow.route().detection(),
            sleep_on: self.modules.is_on(&SleepModule),
        }
    }

    fn update_tray(&mut self) {
        let state = self.tray_state();
        if let Some(tray) = &mut self.tray {
            tray.update(&state);
        }
    }

    fn save_prefs(&mut self) {
        if let Some(store) = &self.store
            && let Err(e) = store.save_prefs(&self.prefs)
        {
            self.report_save("prefs.json", &e);
        }
    }

    fn save_settings(&mut self) {
        if let Some(store) = &self.store
            && let Err(e) = store.save_settings(&self.desktop, &self.modules)
        {
            self.report_save("settings.json", &e);
        }
    }

    /// The statistics saved if keys reached them since the last save.
    fn save_stats(&mut self) {
        if !self.stats_dirty {
            return;
        }
        let Some(store) = &self.store else {
            return;
        };
        if !store.holds_stats() {
            return;
        }
        match store.save_stats(self.keys.flow.route().stats()) {
            Ok(()) => self.stats_dirty = false,
            Err(e) => self.report_save("stats.json", &e),
        }
    }

    /// Everything kept, before quitting.
    fn save_all(&mut self) {
        self.save_stats();
    }

    /// Settings' "Reset Statistics": the typing statistics erased, and saved so at once.
    fn reset_stats(&mut self) {
        self.keys.flow.route_mut().stats_mut().reset();
        self.stats_dirty = true;
        self.save_stats();
    }

    /// A save failed: said once on stderr (the file's name and the OS's error, never contents).
    fn report_save(&mut self, file: &str, e: &std::io::Error) {
        if !self.save_failed {
            self.save_failed = true;
            eprintln!("catav-desktop: {file} couldn't be saved: {e}");
        }
    }
}

/// The system's UI font over the bundled Noto Sans, or the bundled fonts alone; which; and the
/// system face for the windows' text.
fn load_fonts() -> (
    Arc<dyn Fonts + Send + Sync>,
    &'static str,
    Option<FontSource>,
) {
    #[cfg(windows)]
    let system = catav_draw::fonts::WindowsFonts::load();
    #[cfg(target_os = "linux")]
    let system = catav_draw::fonts::LinuxFonts::load();
    match system {
        Some(fonts) => {
            let fonts = Arc::new(fonts);
            let ui = FontSource::of(&fonts);
            (fonts, "system", ui)
        }
        None => (Arc::new(BundledFonts::load()), "bundled", None),
    }
}

/// A seed of its own for each launch (`CatSession`'s default is a fixed 42; the Mac's
/// `CatView` draws one too): std's randomly keyed hasher, over the time and the process id.
fn random_seed() -> u64 {
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    h.write_u128(nanos);
    h.write_u32(std::process::id());
    h.finish()
}

/// The CPU probe's clock: the warm-up, then the measurement of the process's CPU time.
struct Probe {
    args: ProbeArgs,
    measure_from: Instant,
    /// Once measuring: when it began, the CPU time then, and the cycles (Windows x86-64).
    started: Option<(Instant, f64, Option<CycleReading>)>,
    /// While measuring: the loop's wake-ups, the frames stepped and those presented.
    wakes: u64,
    frames: u64,
    presented: u64,
    /// The senses' ticks, and where the last idle time came from.
    ticks: u64,
    idle_source: &'static str,
    has_city: bool,
    /// The tray: "up", or none and why.
    tray: String,
    /// The lines are printed (winit on Windows may call the loop again after `exit`).
    done: bool,
    /// The cat's start.
    start: Instant,
    /// `--open`'s window: its tour of the pages through the warm-up; the warm-up's end seen
    /// (the window closed, or its paints counted from then); its paints said.
    tour: PageTour,
    window_closed: bool,
    counts_from: Option<Counts>,
    counts_said: bool,
}

impl Probe {
    fn new(args: ProbeArgs, start: Instant) -> Probe {
        Probe {
            args,
            measure_from: start + Duration::from_secs_f64(WARM_UP),
            started: None,
            wakes: 0,
            frames: 0,
            presented: 0,
            ticks: 0,
            idle_source: "none yet",
            has_city: false,
            tray: String::new(),
            done: false,
            start,
            tour: PageTour::new(),
            window_closed: false,
            counts_from: None,
            counts_said: false,
        }
    }

    /// `--open`'s window at `now`: through the warm-up, its tour of the pages, each saved beside
    /// the screenshot; at the warm-up's end its last frame saved beside it, then closed (the
    /// measurement that follows is the cat's after a window closed) or, kept open, its paints
    /// counted from then, and said at the measurement's end. The memory said around it.
    fn windows(&mut self, now: Instant, windows: &mut Windows) {
        let Some(surface) = self.args.open else {
            return;
        };
        let name = surface.name();
        if now < self.measure_from {
            if self.args.keep_open || surface != Surface::Settings {
                return;
            }
            let t = now.duration_since(self.start).as_secs_f64();
            if let Some((page, next)) = self.tour.step(t)
                && let Some(window) = windows.get_mut(surface)
            {
                if let Some(path) = &self.args.screenshot {
                    let what = format!("{name}-{page}");
                    save_shot(&window.screenshot(), &beside(path, &what), &what);
                }
                if let Some(next) = next {
                    window.show_page(next);
                }
            }
            return;
        }
        if !self.window_closed {
            self.window_closed = true;
            match windows.get(surface) {
                Some(window) => {
                    println!("PROBE {name} open, {}", memory_line());
                    if let Some(path) = &self.args.screenshot {
                        save_shot(&window.screenshot(), &beside(path, name), name);
                    }
                }
                None => println!("PROBE {name} wasn't open"),
            }
            if self.args.keep_open {
                self.counts_from = windows.get(surface).map(UiWindow::counts);
                println!("PROBE {name} kept open, {}", memory_line());
            } else {
                windows.close(surface);
                println!("PROBE {name} closed, {}", memory_line());
            }
            let _ = std::io::stdout().flush();
            return;
        }
        let ended = self
            .started
            .is_some_and(|(from, ..)| now >= from + Duration::from_secs_f64(self.args.seconds));
        if self.args.keep_open && ended && !std::mem::replace(&mut self.counts_said, true) {
            match (self.counts_from, windows.get(surface)) {
                (Some(from), Some(window)) => {
                    let to = window.counts();
                    println!(
                        "PROBE {name} painted {} passes and {} pane frames while measured",
                        to.passes - from.passes,
                        to.pane_frames - from.pane_frames
                    );
                }
                _ => println!("PROBE {name} wasn't open while measured"),
            }
        }
    }

    /// A wake-up of the loop, with a frame (`Some(presented)`) or without.
    fn count(&mut self, frame: Option<bool>) {
        if self.started.is_none() {
            return;
        }
        self.wakes += 1;
        if let Some(presented) = frame {
            self.frames += 1;
            self.presented += u64::from(presented);
        }
    }

    /// A tick's readings: read (their cost is the app's), counted, not sent.
    fn sensed(&mut self, reading: &Reading) {
        self.ticks += 1;
        self.idle_source = reading.idle_source;
        self.has_city = reading
            .local_time
            .is_some_and(|l| l.zone_latitude.is_some());
    }

    /// Moves the probe on at `now`: when it next needs waking, or `None` when it is done (the
    /// lines printed, the screenshot saved).
    fn tick(
        &mut self,
        now: Instant,
        presenter: &mut OsPresenter,
        timing: &mut Timing,
        keys: &Keys,
    ) -> Option<Instant> {
        if self.done {
            return None;
        }
        let Some((from, cpu, cycles_from)) = self.started else {
            if now < self.measure_from {
                return Some(self.measure_from);
            }
            *timing = Timing::default();
            self.started = Some((now, cpu_time().unwrap_or(f64::NAN), cycles()));
            return Some(now + Duration::from_secs_f64(self.args.seconds));
        };
        let end = from + Duration::from_secs_f64(self.args.seconds);
        if now < end {
            return Some(end);
        }
        self.done = true;
        let wall = now.duration_since(from).as_secs_f64();
        let used = cpu_time().unwrap_or(f64::NAN) - cpu;
        let share = cycles_from
            .zip(cycles())
            .and_then(|(a, b)| a.share_until(&b));
        println!("{}", energy_line(self.args.preset, used, wall, share));
        let failures = presenter.failures();
        let last = match &failures.last {
            Some(why) => format!(" (last: {why})"),
            None => String::new(),
        };
        let name = self.args.preset.name();
        println!(
            "PROBE {name} frames {} ({:.1} fps), presented {}, present failures {}{last}, loop wake-ups {}",
            self.frames,
            self.frames as f64 / wall,
            self.presented,
            failures.count,
            self.wakes
        );
        let [pointer, step, draw, present] = timing.per_frame();
        println!(
            "PROBE {name} µs a frame: pointer {pointer:.0}, step {step:.0}, draw {draw:.0}, present {present:.0}",
        );
        // How many keys, never which.
        let counts = keys.flow.counts().unwrap_or_default();
        println!(
            "PROBE {name} keys: {}, {} key events read, text from {}",
            keys.access
                .map_or("not known yet", KeyboardAccess::describe),
            counts.keys,
            keys.flow.keyboard().translator().source(),
        );
        // How many times a password field took or lost the focus, or the session locked, never
        // where.
        println!(
            "PROBE {name} password fields: {}, {} focus changes, {} lock changes",
            keys.flow
                .route()
                .detection()
                .map_or("not known yet", crate::secure::Detection::describe),
            counts.password_changes,
            counts.lock_changes,
        );
        // Where the senses came from, never what they read.
        println!(
            "PROBE {name} senses: {} ticks, idle from {}, zone city {}",
            self.ticks,
            self.idle_source,
            if self.has_city { "known" } else { "unknown" },
        );
        println!("PROBE {name} tray: {}", self.tray);
        if let Some(surface) = self.args.open {
            println!("PROBE {} after, {}", surface.name(), memory_line());
        }
        if let Some(path) = &self.args.screenshot {
            match presenter.screenshot() {
                Some(shot) => match shot.save(path) {
                    Ok(()) => println!(
                        "SCREENSHOT {} {}x{}, {} visible px",
                        path.display(),
                        shot.width,
                        shot.height,
                        shot.visible_pixels()
                    ),
                    Err(e) => eprintln!("catav-desktop: the screenshot: {e}"),
                },
                None => eprintln!("catav-desktop: no screenshot of the window"),
            }
        }
        let _ = std::io::stdout().flush();
        None
    }
}

/// Saves `shot` to `path`, said on stdout (`SCREENSHOT <path> WxH, <what>`), or why not.
fn save_shot(shot: &Shot, path: &std::path::Path, what: &str) {
    match shot.save(path) {
        Ok(()) => println!(
            "SCREENSHOT {} {}x{}, {what}",
            path.display(),
            shot.width,
            shot.height
        ),
        Err(e) => eprintln!("catav-desktop: the {what} screenshot: {e}"),
    }
}

/// `a.png` → `a-<name>.png`, in the same folder.
fn beside(path: &std::path::Path, name: &str) -> std::path::PathBuf {
    let stem = path
        .file_stem()
        .map_or_else(|| "screenshot".into(), |s| s.to_string_lossy().into_owned());
    path.with_file_name(format!("{stem}-{name}.png"))
}

/// The frames' time in each part: the pointer poll, the step (with the damage), the raster,
/// the present.
#[derive(Default)]
struct Timing {
    frames: u32,
    parts: [Duration; 4],
}

impl Timing {
    fn add(&mut self, parts: [Duration; 4]) {
        self.frames += 1;
        for (sum, part) in self.parts.iter_mut().zip(parts) {
            *sum += part;
        }
    }

    /// Each part's mean, in µs.
    fn per_frame(&self) -> [f64; 4] {
        let n = f64::from(self.frames.max(1));
        self.parts.map(|d| d.as_secs_f64() * 1e6 / n)
    }
}
