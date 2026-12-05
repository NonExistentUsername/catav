//! The tray: the app's menu, as the Mac's menu bar extra (`Catav/UI/MenuBarView.swift`) is in
//! phase 4a:
//! - what the cat is doing (the brain's status line, `CatSession::status_text`; "Hidden" while
//!   hidden), never anything typed;
//! - a line when the keyboard can't be read ([`KEYBOARD_NOTICE`]) or password fields can't be
//!   told ([`PASSWORD_NOTICE`]);
//! - Show Cat, Pause Typing Along (the brain's mirroring pause), Settings…, Quit Catav.
//!
//! The icon is the Mac's menu bar glyph (`MenuBarIcon.swift`'s cat head), drawn at start-up with
//! tiny-skia ([`icon_rgba`]): light with a dark outline and dark eyes, as the Mac's template
//! image can't follow a Windows or Linux panel's colours.
//!
//! On Windows the tray is `tray-icon`'s own (`Shell_NotifyIcon`, a muda popup menu), on winit's
//! thread; on Linux its StatusNotifierItem backend (ksni, on zbus; its own thread), with no GTK.
//! GNOME shows no tray without the AppIndicator extension (Ubuntu has it): there, launching the
//! app again opens Settings and shows the cat (`instance`). The menu's commands come to the loop
//! as user events ([`Tray::new`]'s `send`), on Linux with the panel's XDG activation token when
//! it gave one (a window opened for the command may take the focus with it).

use crate::keys::KeyboardAccess;
use crate::secure::Detection;
use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// The menu's line when the keyboard can't be read (Linux: no udev rule, or another session is
/// the active one; Windows: Raw Input refused) or there is none.
pub const KEYBOARD_NOTICE: &str = "Keyboard not readable — see README";
/// The menu's line when password fields can't be told (no accessibility bus, UI Automation
/// failed): keys then always reach the cat.
pub const PASSWORD_NOTICE: &str = "Password fields: detection unavailable";

/// The icon's size in pixels (the panels scale it).
pub const ICON_SIZE: u32 = 32;

/// What the menu shows.
#[derive(Clone, PartialEq, Debug)]
pub struct TrayState {
    /// The brain's status line.
    pub status: String,
    pub visible: bool,
    /// The mirroring pause (Pause Typing Along).
    pub paused: bool,
    /// `None` until the key reader has looked.
    pub keyboard: Option<KeyboardAccess>,
    /// `None` until the password watcher has said.
    pub detection: Option<Detection>,
}

/// A line of the menu.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum MenuLine {
    /// What the cat is doing (disabled).
    Status(String),
    /// A notice (disabled).
    Notice(&'static str),
    Separator,
    /// Show Cat, checked while it shows.
    Show(bool),
    /// Pause Typing Along, checked while paused.
    Pause(bool),
    /// Settings…
    Settings,
    Quit,
}

/// The menu for `state`.
pub fn menu_lines(state: &TrayState) -> Vec<MenuLine> {
    let status = if state.visible {
        state.status.clone()
    } else {
        "Hidden".to_string()
    };
    let mut lines = vec![MenuLine::Status(status)];
    if matches!(
        state.keyboard,
        Some(KeyboardAccess::Denied | KeyboardAccess::NoDevices)
    ) {
        lines.push(MenuLine::Notice(KEYBOARD_NOTICE));
    }
    if state.detection == Some(Detection::Unavailable) {
        lines.push(MenuLine::Notice(PASSWORD_NOTICE));
    }
    lines.extend([
        MenuLine::Separator,
        MenuLine::Show(state.visible),
        MenuLine::Pause(state.paused),
        MenuLine::Separator,
        MenuLine::Settings,
        MenuLine::Quit,
    ]);
    lines
}

/// What the person asked of the tray.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrayCommand {
    /// Show Cat: show or hide it.
    ToggleVisible,
    /// Pause Typing Along.
    TogglePause,
    /// Settings…: open it, or bring it to the front.
    OpenSettings,
    Quit,
    /// The tray icon itself was clicked (Linux; Windows opens the menu): show the cat.
    Show,
}

impl TrayCommand {
    /// The menu item's id.
    pub fn id(self) -> &'static str {
        match self {
            TrayCommand::ToggleVisible => "catav.show",
            TrayCommand::TogglePause => "catav.pause",
            TrayCommand::OpenSettings => "catav.settings",
            TrayCommand::Quit => "catav.quit",
            TrayCommand::Show => "catav.activate",
        }
    }
}

/// The command a menu item's id stands for.
pub fn command_for(id: &str) -> Option<TrayCommand> {
    [
        TrayCommand::ToggleVisible,
        TrayCommand::TogglePause,
        TrayCommand::OpenSettings,
        TrayCommand::Quit,
    ]
    .into_iter()
    .find(|c| c.id() == id)
}

/// The Mac's menu bar glyph (an 18 × 16 pt cat head with ears) at `size` × `size` pixels, as
/// straight (not premultiplied) RGBA: a light head with a dark outline, and dark eyes.
pub fn icon_rgba(size: u32) -> Vec<u8> {
    let Some(mut pixmap) = Pixmap::new(size, size) else {
        return vec![];
    };
    let s = size as f32 / 18.0;
    let t = Transform::from_scale(s, s).post_translate(0.0, (size as f32 - 16.0 * s) / 2.0);
    // `MenuBarIcon.make`'s silhouette, y down.
    let mut head = PathBuilder::new();
    head.move_to(2.6, 7.6);
    head.line_to(2.5, 2.2);
    head.cubic_to(2.5, 1.2, 3.2, 0.9, 3.8, 1.3);
    head.line_to(6.9, 3.7);
    head.cubic_to(8.2, 3.3, 9.8, 3.3, 11.1, 3.7);
    head.line_to(14.2, 1.3);
    head.cubic_to(14.8, 0.9, 15.5, 1.2, 15.5, 2.2);
    head.line_to(15.4, 7.6);
    head.cubic_to(16.6, 12.0, 13.2, 15.5, 9.0, 15.5);
    head.cubic_to(4.8, 15.5, 1.4, 12.0, 2.6, 7.6);
    head.close();
    let light = paint(0xF2);
    let dark = paint(0x1E);
    if let Some(head) = head.finish() {
        pixmap.fill_path(&head, &light, FillRule::Winding, t, None);
        let outline = Stroke {
            width: 0.9,
            ..Stroke::default()
        };
        pixmap.stroke_path(&head, &dark, &outline, t, None);
    }
    // The open eyes: 1.5 × 3.5 pt, fully rounded, at x 5.5 and 11.
    let eye = Stroke {
        width: 1.5,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    for x in [6.25, 11.75] {
        let mut pb = PathBuilder::new();
        pb.move_to(x, 8.25);
        pb.line_to(x, 10.25);
        if let Some(path) = pb.finish() {
            pixmap.stroke_path(&path, &dark, &eye, t, None);
        }
    }
    crate::png::unpremultiply(pixmap.data())
}

fn paint(grey: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(grey, grey, grey, 255);
    paint.anti_alias = true;
    paint
}

#[cfg(any(windows, target_os = "linux"))]
pub use os::Tray;

#[cfg(any(windows, target_os = "linux"))]
mod os {
    use super::{ICON_SIZE, MenuLine, TrayCommand, TrayState, command_for, icon_rgba, menu_lines};
    use std::sync::{Arc, Mutex};
    use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

    /// The OS's tray icon and its menu, kept in step with the cat.
    pub struct Tray {
        icon: TrayIcon,
        /// The menu as last built, and its items that change.
        shown: TrayState,
        lines: Vec<MenuLine>,
        status: MenuItem,
        show: CheckMenuItem,
        pause: CheckMenuItem,
    }

    impl Tray {
        /// The tray, showing `state`; the menu's commands go to `send` (from the tray's thread
        /// on Linux, the loop's on Windows), each with the panel's XDG activation token for it if
        /// it gave one (Linux). An error if the OS has no tray to offer (Linux: no session bus);
        /// a panel that comes later finds the icon (ksni waits for it).
        pub fn new(
            state: &TrayState,
            send: impl Fn(TrayCommand, Option<String>) + Send + Sync + 'static,
        ) -> Result<Tray, String> {
            let send = Arc::new(Mutex::new(send));
            {
                let send = send.clone();
                MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
                    if let (Some(command), Ok(send)) = (command_for(event.id.as_ref()), send.lock())
                    {
                        send(command, activation_token());
                    }
                })));
            }
            // Clicks on the icon: Windows opens the menu; a Linux panel's left click
            // ("Activate") shows the cat. Moves and the rest are dropped here (with no
            // handler they would pile up in tray-icon's channel).
            TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
                let activate = cfg!(target_os = "linux")
                    && matches!(
                        event,
                        TrayIconEvent::Click {
                            button: tray_icon::MouseButton::Left,
                            ..
                        }
                    );
                if activate && let Ok(send) = send.lock() {
                    send(TrayCommand::Show, None);
                }
            }));
            let icon = Icon::from_rgba(icon_rgba(ICON_SIZE), ICON_SIZE, ICON_SIZE)
                .map_err(|e| format!("the tray icon: {e}"))?;
            let (menu, status, show, pause) = build(state);
            let icon = TrayIconBuilder::new()
                .with_id("catav")
                .with_tooltip("Catav")
                .with_title("Catav")
                .with_icon(icon)
                .with_menu(Box::new(menu))
                .build()
                .map_err(|e| format!("the tray: {e}"))?;
            Ok(Tray {
                icon,
                shown: state.clone(),
                lines: menu_lines(state),
                status,
                show,
                pause,
            })
        }

        /// The menu shows `state`: its items' text and checks changed in place, the menu built
        /// again when a notice comes or goes. Nothing is done if nothing changed.
        pub fn update(&mut self, state: &TrayState) {
            if *state == self.shown {
                return;
            }
            let lines = menu_lines(state);
            let notices = |lines: &[MenuLine]| -> Vec<MenuLine> {
                lines
                    .iter()
                    .filter(|l| matches!(l, MenuLine::Notice(_)))
                    .cloned()
                    .collect()
            };
            if notices(&lines) == notices(&self.lines) {
                for line in &lines {
                    match line {
                        MenuLine::Status(text) => self.status.set_text(text),
                        MenuLine::Show(on) => self.show.set_checked(*on),
                        MenuLine::Pause(on) => self.pause.set_checked(*on),
                        _ => {}
                    }
                }
            } else {
                let (menu, status, show, pause) = build(state);
                self.icon.set_menu(Some(Box::new(menu)));
                (self.status, self.show, self.pause) = (status, show, pause);
            }
            self.lines = lines;
            self.shown = state.clone();
        }
    }

    /// The panel's XDG activation token for the menu click being handled (ksni's, read inside
    /// its callback; best effort: the token can come after the click, or never).
    #[cfg(target_os = "linux")]
    fn activation_token() -> Option<String> {
        ksni::current_xdg_activation_token()
    }

    #[cfg(windows)]
    fn activation_token() -> Option<String> {
        None
    }

    /// The menu for `state`, and its items that change.
    fn build(state: &TrayState) -> (Menu, MenuItem, CheckMenuItem, CheckMenuItem) {
        let menu = Menu::new();
        let status = MenuItem::with_id("catav.status", "", false, None);
        let show = CheckMenuItem::with_id(
            TrayCommand::ToggleVisible.id(),
            "Show Cat",
            true,
            true,
            None,
        );
        let pause = CheckMenuItem::with_id(
            TrayCommand::TogglePause.id(),
            "Pause Typing Along",
            true,
            false,
            None,
        );
        for line in menu_lines(state) {
            let added = match line {
                MenuLine::Status(text) => {
                    status.set_text(text);
                    menu.append(&status)
                }
                MenuLine::Notice(text) => menu.append(&MenuItem::new(text, false, None)),
                MenuLine::Separator => menu.append(&PredefinedMenuItem::separator()),
                MenuLine::Show(on) => {
                    show.set_checked(on);
                    menu.append(&show)
                }
                MenuLine::Pause(on) => {
                    pause.set_checked(on);
                    menu.append(&pause)
                }
                MenuLine::Settings => menu.append(&MenuItem::with_id(
                    TrayCommand::OpenSettings.id(),
                    "Settings…",
                    true,
                    None,
                )),
                MenuLine::Quit => menu.append(&MenuItem::with_id(
                    TrayCommand::Quit.id(),
                    "Quit Catav",
                    true,
                    None,
                )),
            };
            // Appending a fresh item to a fresh menu doesn't fail.
            let _ = added;
        }
        (menu, status, show, pause)
    }
}
