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
//! its eyes, and their keys go no further. The key flow ([`crate::flow::KeyFlow`]) takes the keys
//! and those messages in their order, through the keyboard and the password gate to the
//! statistics and the cat; the loop wakes the pacer and saves what it says. So do the tray's
//! commands and a second launch's request for Settings ([`crate::instance`]).
//!
//! Catav's own windows (Settings; [`crate::ui`]) are windows of the same loop, made when opened
//! and dropped when closed: each window's events go to it by id, and the cat's presenter gets
//! only its own window's (a closed window's late `Destroyed` reaches nobody). They paint at the
//! loop's turn when input, egui or a playing cat pane asks, from a model of the cat's settings
//! made only then, and the loop's `WaitUntil` takes their next paint; with none open they cost
//! the loop nothing. What the person changes in them goes through [`Cat::apply`].
//!
//! The cat is the desktop's ([`catav_shell::app::Desktop`]): Ctrl shortcuts, its availability,
//! pop-ups off, Large, a random seed, fonts from the system over the bundled ones; its settings,
//! preferences and statistics from the config folder ([`crate::store::Store`]); its corner from
//! the anchor remembered for its display ([`crate::place`]), stored when an Alt-drag ends.
//!
//! The probe (`--probe`) runs the same app on the defaults and its preset: nothing is read or
//! written, there is no single instance, and the person's keys, the password and lock watchers'
//! word and the senses' readings are read and counted but go no further than the count.

use crate::autostart::OsLoginItem;
use crate::instance::{Listener, Request};
use crate::keys::linux::Message;
use crate::probe::{Command, ProbeArgs};
use crate::secure::FocusMessage;
use crate::secure::lock::LockMessage;
use crate::tray::{Anchor, TrayCommand};
use crate::ui::host::{
    OsRaise, Place, Routed, UiWindow, Windows, popover_origin, route_event, system_theme,
};
use crate::ui::settings::SettingsView;
use crate::ui::stats::StatsView;
use crate::ui::welcome::{self, WelcomeView};
use crate::ui::{Action, Model, Surface};
use catav_shell::form::Change;
use std::io::Write;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, DeviceEvents, EventLoop, EventLoopProxy};
use winit::window::WindowId;

mod cat;
mod probe;
mod timing;

use cat::Cat;
use probe::memory_line;

/// A click on the tray icon this soon after the statistics window closed for losing the focus is
/// the click that did it: the window stays closed.
const REOPEN: Duration = Duration::from_millis(400);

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
    // registration wins) and is the key reader's.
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
