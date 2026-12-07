//! The tray's menu and icon, on any OS (the OS's tray, `tray-icon`, shows them on Windows and
//! Linux): what the cat is doing (the brain's status line, never anything typed), a line when
//! the keyboard can't be read or password fields can't be told, Show Cat, Pause Typing Along,
//! Nap Now (only while Sleep is on), Statistics…, Settings… and Quit Catav; a left click on the
//! icon opens the statistics, next to where it was clicked; the Mac's menu bar glyph, drawn at start-up.

use catav_desktop::keys::KeyboardAccess;
use catav_desktop::secure::Detection;
use catav_desktop::tray::{
    Anchor, ICON_SIZE, KEYBOARD_NOTICE, MenuLine, PASSWORD_NOTICE, TrayCommand, TrayState,
    anchor_of, click_command, command_for, icon_rgba, menu_lines,
};

fn state() -> TrayState {
    TrayState {
        status: "Watching you type".to_string(),
        visible: true,
        paused: false,
        keyboard: Some(KeyboardAccess::Ok),
        detection: Some(Detection::Watching),
        sleep_on: false,
    }
}

/// The menu as the cat is: its status (or "Hidden"), the notices that apply, Show Cat checked
/// while it shows, Pause Typing Along checked while paused, Statistics… and Settings… just above
/// Quit.
#[test]
fn the_menu_shows_the_cats_state() {
    use MenuLine::*;
    assert_eq!(
        menu_lines(&state()),
        vec![
            Status("Watching you type".to_string()),
            Separator,
            Show(true),
            Pause(false),
            Separator,
            Stats,
            Settings,
            Quit,
        ]
    );

    let hidden = TrayState {
        visible: false,
        paused: true,
        ..state()
    };
    let lines = menu_lines(&hidden);
    assert_eq!(lines[0], Status("Hidden".to_string()));
    assert!(lines.contains(&Show(false)) && lines.contains(&Pause(true)));

    // The keyboard unreadable (no udev rule, another session) or absent; password fields not
    // detectable: a line each, under the status. Not known yet: nothing.
    for access in [KeyboardAccess::Denied, KeyboardAccess::NoDevices] {
        let s = TrayState {
            keyboard: Some(access),
            detection: Some(Detection::Unavailable),
            ..state()
        };
        let lines = menu_lines(&s);
        assert_eq!(lines[1], Notice(KEYBOARD_NOTICE), "{access:?}");
        assert_eq!(lines[2], Notice(PASSWORD_NOTICE));
        assert_eq!(lines[3], Separator);
    }
    assert_eq!(KEYBOARD_NOTICE, "Keyboard not readable — see README");
    assert_eq!(PASSWORD_NOTICE, "Password fields: detection unavailable");
    let unknown = TrayState {
        keyboard: None,
        detection: None,
        ..state()
    };
    assert!(!menu_lines(&unknown).iter().any(|l| matches!(l, Notice(_))));
}

/// The menu's items say what they do by id; nothing else is a command.
#[test]
fn menu_ids_are_commands() {
    for command in [
        TrayCommand::ToggleVisible,
        TrayCommand::TogglePause,
        TrayCommand::NapNow,
        TrayCommand::OpenStats,
        TrayCommand::OpenSettings,
        TrayCommand::Quit,
    ] {
        assert_eq!(command_for(command.id()), Some(command));
    }
    assert_eq!(TrayCommand::OpenSettings.id(), "catav.settings");
    assert_eq!(TrayCommand::OpenStats.id(), "catav.stats");
    assert_eq!(TrayCommand::NapNow.id(), "catav.nap");
    assert_eq!(command_for("catav.status"), None);
    assert_eq!(command_for(""), None);
}

/// The icon is the Mac's menu bar glyph (a cat's head with ears), light with a dark outline and
/// dark eyes so it reads on light and dark panels: square RGBA, its corners clear.
#[test]
fn the_icon_is_the_cats_head() {
    let rgba = icon_rgba(ICON_SIZE);
    let size = ICON_SIZE as usize;
    assert_eq!(rgba.len(), size * size * 4);
    let px = |x: usize, y: usize| {
        let i = (y * size + x) * 4;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    };
    assert_eq!(px(0, 0)[3], 0);
    assert_eq!(px(size - 1, size - 1)[3], 0);
    assert_eq!(px(size / 2, 1)[3], 0, "between the ears");
    // The face between the eyes, below them: light and opaque.
    let face = px(size / 2, size * 3 / 4);
    assert!(face[3] == 255 && face[0] > 200, "{face:?}");
    // The left eye: dark.
    let eye = px(size * 11 / 32, size * 18 / 32);
    assert!(eye[3] > 200 && eye[0] < 90, "{eye:?}");
    let opaque = rgba.chunks_exact(4).filter(|p| p[3] > 128).count();
    assert!(opaque > size * size / 3, "{opaque}");
}

/// Nap Now is in the menu only while Sleep is on, after Pause Typing Along; enabled while the cat
/// shows (the Mac's is disabled while hidden).
#[test]
fn nap_now_only_with_sleep_on() {
    use MenuLine::*;
    let napping = TrayState {
        sleep_on: true,
        ..state()
    };
    assert_eq!(
        menu_lines(&napping),
        vec![
            Status("Watching you type".to_string()),
            Separator,
            Show(true),
            Pause(false),
            Nap(true),
            Separator,
            Stats,
            Settings,
            Quit,
        ]
    );
    let hidden = TrayState {
        visible: false,
        ..napping
    };
    assert!(menu_lines(&hidden).contains(&Nap(false)));
    assert!(!menu_lines(&state()).iter().any(|l| matches!(l, Nap(_))));
}

/// A left click on the icon, once released, opens the statistics; a press, or another button
/// (the menu is the right one's), doesn't.
#[test]
fn left_click_opens_stats() {
    assert_eq!(click_command(true, true), Some(TrayCommand::OpenStats));
    assert_eq!(click_command(true, false), None);
    assert_eq!(click_command(false, true), None);
    assert_eq!(click_command(false, false), None);
}

/// Where the window goes: the icon's rectangle when the OS gives one (Windows), else the click's
/// point (Linux), and nothing when a panel gives neither (it says 0, 0).
#[test]
fn the_click_says_where_to_open() {
    let icon = anchor_of(((1800.4, 1040.0), (32, 40)), (1810.0, 1050.0));
    assert_eq!(
        icon,
        Some(Anchor {
            x: 1800,
            y: 1040,
            width: 32,
            height: 40
        })
    );
    let point = anchor_of(((0.0, 0.0), (0, 0)), (1810.0, 12.0));
    assert_eq!(
        point,
        Some(Anchor {
            x: 1810,
            y: 12,
            width: 0,
            height: 0
        })
    );
    assert_eq!(anchor_of(((0.0, 0.0), (0, 0)), (0.0, 0.0)), None);
    assert_eq!(anchor_of(((f64::NAN, 0.0), (32, 32)), (0.0, 0.0)), None);
}

/// FW3: a left click on the icon carries the panel's XDG activation token, as a menu click does
/// (on KDE the statistics window takes the focus with it, and so closes when it loses it): on a
/// session bus (Docker's `dbus-run-session`), a panel's calls on the icon's StatusNotifierItem,
/// `ProvideXdgActivationToken` then `Activate`, reach the app as Statistics with that token.
#[cfg(target_os = "linux")]
#[test]
fn the_icon_click_carries_the_activation_token() {
    use catav_desktop::tray::Tray;
    use std::sync::mpsc;
    use std::time::Duration;
    if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
        eprintln!("no session bus: the panel's calls are skipped");
        return;
    }
    let (sent, clicks) = mpsc::channel();
    let tray = match Tray::new(&state(), move |command, token, _| {
        let _ = sent.send((command, token));
    }) {
        Ok(tray) => tray,
        Err(e) => {
            eprintln!("no tray ({e}): the panel's calls are skipped");
            return;
        }
    };
    let bus = zbus::blocking::Connection::session().expect("the session bus");
    let dbus = zbus::blocking::fdo::DBusProxy::new(&bus).expect("the bus's own object");
    // The icon's item: org.kde.StatusNotifierItem-<pid>-<n>, once ksni's thread has it.
    let prefix = format!("org.kde.StatusNotifierItem-{}-", std::process::id());
    let item = (0..50)
        .find_map(|_| {
            let found = dbus
                .list_names()
                .ok()?
                .into_iter()
                .find(|n| n.as_str().starts_with(&prefix));
            if found.is_none() {
                std::thread::sleep(Duration::from_millis(100));
            }
            found
        })
        .expect("the icon's item on the bus");
    let item = item.as_str();
    let (path, interface) = ("/StatusNotifierItem", Some("org.kde.StatusNotifierItem"));
    bus.call_method(
        Some(item),
        path,
        interface,
        "ProvideXdgActivationToken",
        &("catav-test-token",),
    )
    .expect("ProvideXdgActivationToken");
    bus.call_method(Some(item), path, interface, "Activate", &(10i32, 20i32))
        .expect("Activate");
    let (command, token) = clicks
        .recv_timeout(Duration::from_secs(5))
        .expect("the click's command");
    assert_eq!(command, TrayCommand::OpenStats);
    assert_eq!(token.as_deref(), Some("catav-test-token"));
    drop(tray);
}
