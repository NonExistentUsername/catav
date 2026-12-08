//! The cat on screen: its window, frames, keys, senses, tray and saved files. `Cat::new` starts
//! it in named steps; the loop in the parent module calls the rest.

use super::UserEvent;
use super::probe::Probe;
use super::timing::Timing;
use crate::flow::{Flowed, KeyFlow};
use crate::hit::{canvas_point, hit_region, takes_pointer};
use crate::hotkey::Shortcuts;
use crate::keys::linux::Message;
use crate::keys::{Keyboard, KeyboardAccess, Labeler, layout_of};
use crate::place::{Display, Keeper, Placing, display_of, gripped, position, target_display};
use crate::present::{Presenter, Signal};
use crate::probe::{ProbeArgs, TYPING_INTERVAL, probe_day};
use crate::secure::lock::LockMessage;
use crate::secure::{FocusMessage, KeyRoute, spawn_source};
use crate::senses::Senses;
use crate::senses::headphones::{availability, sound_server_found};
use crate::senses::time::local_day;
use crate::store::{Store, config_dir};
use crate::tray::{Tray, TrayCommand, TrayState};
use crate::ui::fonts::FontSource;
use crate::ui::{Model, ShortcutUi, StatsData};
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
use catav_shell::stats::StatsTracker;
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tiny_skia::Pixmap;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};

#[cfg(windows)]
pub(super) type OsPresenter = crate::present::windows::Win32Presenter;
#[cfg(target_os = "linux")]
pub(super) type OsPresenter = crate::present::x11::X11Presenter;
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

/// The shortest gap between two typing-speed samples (the Mac's `sampleTyping`).
const WPM_SAMPLE: Duration = Duration::from_secs(5);

/// The cat on screen.
pub(super) struct Cat {
    pub(super) desktop: Desktop,
    /// The module settings the brain's config was made from.
    modules: ModuleSettings,
    pub(super) prefs: AppPrefs,
    /// The config folder's files (none for the probe, or without a folder).
    store: Option<Store>,
    driver: CatDriver,
    pub(super) pacer: FramePacer,
    pub(super) presenter: OsPresenter,
    /// The frame the window shows: its pixels at the window's size.
    frame: Pixmap,
    cache: Cache,
    /// The cat's width in points (the Large size), and its window's display's scale.
    width: f64,
    scale: f64,
    viewport: Viewport,
    hit: [PixelRect; 2],
    /// The anchor, the displays as last looked at, and the window's moves.
    pub(super) keeper: Keeper,
    /// The cat's clock starts with the window.
    start: Instant,
    pub(super) next_frame: Instant,
    /// The pointer goes to the cat (not in the probe, as on the Mac).
    tracks_pointer: bool,
    grabbable: bool,
    /// When the frames' pointer poll last saw the person grip the cat (Alt and a button over it).
    gripped_at: Option<f64>,
    pub(super) senses: Senses,
    /// The minute of the day at the last tick, for bedtime between the 30 s checks.
    local_minute: Option<i64>,
    tray: Option<Tray>,
    /// The system's UI face the cat's text draws with, for the windows' text.
    pub(super) ui_font: Option<FontSource>,
    /// The cat's fonts, for the windows' cats (a ▶ preview, the Cat tab's).
    pub(super) fonts: Arc<dyn Fonts + Send + Sync>,
    /// Keys reached the statistics since they were saved (every 30 s, and on quit).
    stats_dirty: bool,
    /// The last typing-speed sample.
    wpm_sampled: Option<Instant>,
    /// A save failed and said so (once).
    save_failed: bool,
    /// Where the frames' time goes (the probe reports it).
    pub(super) timing: Timing,
    demo: Option<DemoTyper>,
    pub(super) probe: Option<Probe>,
    pub(super) keys: Keys,
    /// The hide shortcut's recorder and registration state.
    shortcuts: Shortcuts,
    /// Windows' registration of the hide shortcut.
    #[cfg(windows)]
    hotkey: Option<crate::hotkey::Hotkey>,
}

/// The keyboard: the OS's keys made into the cat's, the password gate before the statistics
/// and the cat, and what the tray shows.
pub(super) struct Keys {
    /// The keyboard and the password and lock gate (the statistics, the keyboard's shape the cat
    /// has, whether password fields can be told), fed in order; the probe's only counts.
    pub(super) flow: KeyFlow<OsTranslator>,
    /// Windows: Raw Input's records, waiting for the loop's turn.
    queue: OsQueue,
    /// `None` until the reader has looked (Linux).
    pub(super) access: Option<KeyboardAccess>,
    /// The keycap labels in the person's layout, for the cat and Settings' cats.
    labels: Labeler<OsLabels>,
}

impl Keys {
    /// The keyboard for `layout`, its flow through `route` (the probe's only counts), Raw Input's
    /// queue (Windows) and the labels.
    fn new(
        layout: PhysicalLayout,
        route: KeyRoute,
        access: Option<KeyboardAccess>,
        counting: bool,
    ) -> Keys {
        let keyboard = Keyboard::new(OsTranslator::new(), layout);
        Keys {
            flow: if counting {
                KeyFlow::counting(keyboard, route)
            } else {
                KeyFlow::new(keyboard, route)
            },
            #[cfg(windows)]
            queue: crate::flow::RawQueue::new(crate::keys::windows::Win32Input),
            #[cfg(target_os = "linux")]
            queue: (),
            access,
            labels: Labeler::new(OsLabels::new()),
        }
    }
}

impl Cat {
    pub(super) fn new(
        event_loop: &ActiveEventLoop,
        probe: Option<ProbeArgs>,
        proxy: &EventLoopProxy<UserEvent>,
    ) -> Result<Cat, String> {
        // Headphones are read through `pactl` on Linux: without it the feature is unavailable.
        let sound = sound_server_found();
        let desktop = Desktop::with_availability(availability(sound));
        let mut store = open_store(probe.is_some());
        let (prefs, modules) = load_settings(&desktop, store.as_ref(), probe.as_ref());
        let stats = load_stats(&desktop, store.as_mut());
        let seed = random_seed();
        let (fonts, fonts_name, ui_font) = load_fonts();
        // An ISO keyboard learned in an earlier run: the cat starts with its shape.
        let layout = layout_of(&prefs);
        let mut driver = desktop.driver(&prefs, modules.clone(), layout, seed, Some(fonts.clone()));
        if probe.is_some() {
            driver.receive(&probe_day(), 0.0);
        }

        let CatWindow {
            displays,
            scale,
            width,
            viewport,
            size,
            presenter,
            hit,
            frame,
        } = open_window(event_loop, &mut driver, &prefs)?;
        let visible = prefs.cat_visible;

        let access = start_key_reader(&presenter, proxy);
        let route = KeyRoute::new(stats, layout);
        // Windows: the watcher's word overtakes the input still pending (`crate::flow`), so the
        // gate opens late after a field.
        #[cfg(windows)]
        let route = route.with_exit_hold(crate::secure::EXIT_HOLD);
        start_password_watcher(proxy);
        #[cfg(target_os = "linux")]
        start_lock_watcher(proxy);
        let keys = Keys::new(layout, route, access, probe.is_some());
        #[cfg(windows)]
        let hotkey = register_hide_shortcut(probe.is_some(), proxy);

        let start = Instant::now();
        let demo = demo_typer(probe.as_ref(), seed);
        let probe = probe.map(|args| {
            announce_probe(&args, &presenter, size, scale, fonts_name);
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
        cat.start_tray(proxy);
        cat.relabel(start, false);
        cat.settle(start, visible);
        Ok(cat)
    }

    /// The tray, on this thread (Windows: its window's messages are winit's loop's); the probe
    /// reports how it came up.
    fn start_tray(&mut self, proxy: &EventLoopProxy<UserEvent>) {
        let tray = {
            let proxy = proxy.clone();
            Tray::new(&self.tray_state(), move |command, activation, anchor| {
                let _ = proxy.send_event(UserEvent::Tray(command, activation, anchor));
            })
        };
        let said = match tray {
            Ok(tray) => {
                self.tray = Some(tray);
                "up".to_string()
            }
            Err(e) => {
                eprintln!("catav-desktop: no tray ({e}); launch the app again to show the cat");
                format!("none ({e})")
            }
        };
        if let Some(probe) = &mut self.probe {
            probe.tray = said;
        }
    }

    /// A hidden cat starts paused; the window then takes the scale of the display it is on,
    /// should that differ from the one it was sized for.
    fn settle(&mut self, start: Instant, visible: bool) {
        if !visible {
            // No purr to stop: the desktop has no sound yet.
            let _ = self.driver.set_paused(true);
            self.pacer.set_paused(true);
        }
        // The window's own display, should its scale differ from the one it was sized for: the
        // window takes its size, then its corner for that size.
        let actual = self.presenter.scale();
        if self.relayout(actual, start) {
            self.replace();
        }
    }

    /// What the windows show, in `theme`: the cat's settings, what the keyboard and password
    /// watchers can do, the time zone; the statistics' figures if `stats`.
    pub(super) fn model(&self, theme: egui::Theme, stats: bool) -> Model {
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
    pub(super) fn display(&self) -> Option<Display> {
        let on = self
            .presenter
            .frame()
            .and_then(|frame| display_of(self.keeper.displays(), frame));
        on.or_else(|| self.keeper.target()).copied()
    }

    /// One frame at `now`, and when the next one is due; whether it was presented.
    pub(super) fn frame(&mut self, now: Instant) -> bool {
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
    pub(super) fn take_signals(&mut self, now: Instant) -> bool {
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
    pub(super) fn tick(&mut self, now: Instant) {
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
    pub(super) fn take_keys(&mut self, now: Instant) -> Option<Instant> {
        let t = self.time(now);
        let flowed = self
            .keys
            .flow
            .turn(&mut self.keys.queue, t, &mut self.driver, local_day);
        self.flowed(flowed, now)
    }

    /// A message from the Linux key reader.
    pub(super) fn reader_message(&mut self, message: Message, now: Instant) {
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
    pub(super) fn password_message(&mut self, message: FocusMessage, now: Instant) {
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
    pub(super) fn lock_message(&mut self, message: LockMessage, now: Instant) {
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
    pub(super) fn tray_command(&mut self, command: TrayCommand, now: Instant) -> bool {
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
    pub(super) fn nap_now(&mut self, now: Instant) {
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
    pub(super) fn apply(&mut self, change: Change, now: Instant) {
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
    pub(super) fn toggle_visible(&mut self, now: Instant) {
        self.apply(Change::Visible(!self.prefs.cat_visible), now);
    }

    /// What Settings' recorder shows.
    pub(super) fn shortcut_ui(&self) -> ShortcutUi {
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
    pub(super) fn record_shortcut(&mut self, on: bool) {
        self.shortcuts.set_recording(on);
        self.keys.flow.set_recording(on);
        self.sync_shortcut();
    }

    /// Ends recording if Settings is gone or lost the focus ([`Shortcuts::must_stop`]): the saved
    /// shortcut is put back.
    pub(super) fn end_recording_if_due(&mut self, settings_open: bool, blurred: bool) {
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
    pub(super) fn save_all(&mut self) {
        self.save_stats();
    }

    /// Settings' "Reset Statistics": the typing statistics erased, and saved so at once.
    pub(super) fn reset_stats(&mut self) {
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

/// The config folder's files; the probe runs on the defaults and writes nothing, so it gets none.
fn open_store(probing: bool) -> Option<Store> {
    match (probing, config_dir()) {
        (false, Some(dir)) => match Store::open(&dir) {
            Ok(store) => Some(store),
            Err(e) => {
                eprintln!("catav-desktop: the config folder: {e}; nothing will be kept");
                None
            }
        },
        (false, None) => {
            eprintln!("catav-desktop: no config folder; nothing will be kept");
            None
        }
        (true, _) => None,
    }
}

/// The preferences and the module settings, from `store` or the defaults; the probe's preset
/// configures the modules and the cat is shown.
fn load_settings(
    desktop: &Desktop,
    store: Option<&Store>,
    probe: Option<&ProbeArgs>,
) -> (AppPrefs, ModuleSettings) {
    let mut prefs = store.map_or(AppPrefs::desktop(), Store::load_prefs);
    let mut modules = match store {
        Some(store) => store.load_settings(desktop),
        None => desktop.load_settings(&MemoryStorage::new()),
    };
    if let Some(p) = probe {
        p.preset.configure(&mut modules);
        prefs.cat_visible = true;
    }
    (prefs, modules)
}

/// The statistics, from `store` or empty.
fn load_stats(desktop: &Desktop, store: Option<&mut Store>) -> StatsTracker {
    match store {
        Some(store) => store.load_stats(desktop),
        None => desktop.stats(),
    }
}

/// What `open_window` made: the displays as looked at, the cat's size on the target display
/// and its window.
struct CatWindow {
    displays: Vec<Display>,
    scale: f64,
    width: f64,
    viewport: Viewport,
    /// The viewport's pixels.
    size: (u32, u32),
    presenter: OsPresenter,
    hit: [PixelRect; 2],
    frame: Pixmap,
}

/// The cat's window, on the display the anchor (or the preference, or the primary) names, at its
/// scale, sized for `driver`'s cat.
fn open_window(
    event_loop: &ActiveEventLoop,
    driver: &mut CatDriver,
    prefs: &AppPrefs,
) -> Result<CatWindow, String> {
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
    #[cfg(windows)]
    let mut presenter = {
        let _ = event_loop;
        OsPresenter::new(size, at)?
    };
    #[cfg(target_os = "linux")]
    let mut presenter = OsPresenter::new(event_loop, size, at, prefs.cat_visible)?;
    let hit = hit_region(&viewport);
    presenter.set_hit_region(&hit);
    let frame = Pixmap::new(size.0, size.1).ok_or("no pixels for the cat")?;
    Ok(CatWindow {
        displays,
        scale,
        width,
        viewport,
        size,
        presenter,
        hit,
        frame,
    })
}

/// Windows: Raw Input at the cat's window; says whether the keyboard can be read.
#[cfg(windows)]
fn start_key_reader(
    presenter: &OsPresenter,
    _proxy: &EventLoopProxy<UserEvent>,
) -> Option<KeyboardAccess> {
    Some(match crate::keys::windows::register(presenter.hwnd()) {
        Ok(()) => KeyboardAccess::Ok,
        Err(_) => KeyboardAccess::Denied,
    })
}

/// Linux: the evdev reader thread, sending its keys to the loop; `None` until it has looked,
/// `Denied` if it couldn't start.
#[cfg(target_os = "linux")]
fn start_key_reader(
    _presenter: &OsPresenter,
    proxy: &EventLoopProxy<UserEvent>,
) -> Option<KeyboardAccess> {
    let proxy = proxy.clone();
    let reader =
        crate::keys::linux::spawn_reader(crate::keys::linux::INPUT_DIR.into(), move |message| {
            proxy.send_event(UserEvent::Keys(message)).is_ok()
        });
    reader.is_err().then_some(KeyboardAccess::Denied)
}

/// The password watcher: its own thread, as long as the loop takes its messages. If the thread
/// can't start, `spawn_source` says so on stderr and sends "not detectable".
fn start_password_watcher(proxy: &EventLoopProxy<UserEvent>) {
    let _ = {
        let proxy = proxy.clone();
        spawn_source(OsFocus::new(), move |message| {
            proxy.send_event(UserEvent::Password(message)).is_ok()
        })
    };
}

/// The lock watcher (Linux; Windows' lock comes with the session's notifications).
#[cfg(target_os = "linux")]
fn start_lock_watcher(proxy: &EventLoopProxy<UserEvent>) {
    let proxy = proxy.clone();
    let watcher = crate::secure::lock::LogindLock::new();
    let spawned = crate::secure::lock::spawn_lock(watcher, move |message| {
        proxy.send_event(UserEvent::Lock(message)).is_ok()
    });
    if let Err(e) = spawned {
        eprintln!("catav-desktop: no thread for the lock screen's watcher: {e}");
    }
}

/// Windows registers the hide shortcut with the OS (the probe's cat has none).
#[cfg(windows)]
fn register_hide_shortcut(
    probing: bool,
    proxy: &EventLoopProxy<UserEvent>,
) -> Option<crate::hotkey::Hotkey> {
    if probing {
        return None;
    }
    let proxy = proxy.clone();
    crate::hotkey::Hotkey::new(move || {
        let _ = proxy.send_event(UserEvent::Hotkey);
    })
    .map_err(|e| eprintln!("catav-desktop: no hide shortcut: {e}"))
    .ok()
}

/// The probe's typing, if its preset types: the demo typist, seeded with `seed`.
fn demo_typer(probe: Option<&ProbeArgs>, seed: u64) -> Option<DemoTyper> {
    probe.and_then(|p| p.preset.typing_text()).map(|text| {
        let mut demo = DemoTyper::new(seed);
        demo.set_key_interval(TYPING_INTERVAL..=TYPING_INTERVAL);
        demo.set_text(Some(&text), 0.0);
        demo
    })
}

/// The probe's first line: its preset, the window, the pixels and the fonts.
fn announce_probe(
    args: &ProbeArgs,
    presenter: &OsPresenter,
    size: (u32, u32),
    scale: f64,
    fonts_name: &str,
) {
    println!(
        "PROBE {} {}, {}x{} px at {} %, fonts {fonts_name}",
        args.preset.name(),
        presenter.describe(),
        size.0,
        size.1,
        (scale * 100.0).round()
    );
    let _ = std::io::stdout().flush();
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
