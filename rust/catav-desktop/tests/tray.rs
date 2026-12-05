//! The tray's menu and icon, on any OS (the OS's tray, `tray-icon`, shows them on Windows and
//! Linux): what the cat is doing (the brain's status line, never anything typed), a line when
//! the keyboard can't be read or password fields can't be told, Show Cat, Pause Typing Along,
//! Settings… and Quit Catav; the Mac's menu bar glyph, drawn at start-up.

use catav_desktop::keys::KeyboardAccess;
use catav_desktop::secure::Detection;
use catav_desktop::tray::{
    ICON_SIZE, KEYBOARD_NOTICE, MenuLine, PASSWORD_NOTICE, TrayCommand, TrayState, command_for,
    icon_rgba, menu_lines,
};

fn state() -> TrayState {
    TrayState {
        status: "Watching you type".to_string(),
        visible: true,
        paused: false,
        keyboard: Some(KeyboardAccess::Ok),
        detection: Some(Detection::Watching),
    }
}

/// The menu as the cat is: its status (or "Hidden"), the notices that apply, Show Cat checked
/// while it shows, Pause Typing Along checked while paused, Settings… just above Quit.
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
        TrayCommand::OpenSettings,
        TrayCommand::Quit,
    ] {
        assert_eq!(command_for(command.id()), Some(command));
    }
    assert_eq!(TrayCommand::OpenSettings.id(), "catav.settings");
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
