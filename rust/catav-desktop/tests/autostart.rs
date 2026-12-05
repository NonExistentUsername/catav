//! Launch at login (`catav_desktop::autostart`): the Linux autostart entry, the Windows Run
//! value. Nothing here touches the person's real config folder or registry: the writers take
//! the place to write to (a folder of the test's own; a registry key of its own, under Wine's
//! or Windows' HKCU).

use catav_desktop::autostart::{entry, exec_value, is_enabled_in, run_value, set_in};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// A fresh folder of this test's own under the temp folder.
fn scratch(test: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!(
        "catav-autostart-{test}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Turning it on writes the exact entry for the running program; it reads back as on; turning it
/// off removes the file (again, harmlessly).
#[test]
fn autostart_desktop_entry() {
    let dir = scratch("entry");
    assert!(!is_enabled_in(&dir));
    set_in(&dir, true).unwrap();
    let file = dir.join("autostart").join("catav.desktop");
    let text = std::fs::read_to_string(&file).unwrap();
    assert_eq!(text, entry(&std::env::current_exe().unwrap()));
    assert!(is_enabled_in(&dir));
    // On twice is still one entry; no half-written file is left beside it.
    set_in(&dir, true).unwrap();
    assert_eq!(std::fs::read_dir(dir.join("autostart")).unwrap().count(), 1);
    set_in(&dir, false).unwrap();
    assert!(!file.exists() && !is_enabled_in(&dir));
    set_in(&dir, false).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The entry's lines, pinned for a path with a space.
#[test]
fn the_entry_says_what_the_desktop_needs() {
    assert_eq!(
        entry(Path::new("/opt/Catav App/catav-desktop")),
        "[Desktop Entry]\nType=Application\nName=Catav\nExec=\"/opt/Catav App/catav-desktop\"\nX-GNOME-Autostart-enabled=true\n"
    );
}

/// An entry the person (or their desktop's settings) turned off reads as off.
#[test]
fn a_disabled_entry_is_off() {
    let dir = scratch("disabled");
    set_in(&dir, true).unwrap();
    let file = dir.join("autostart").join("catav.desktop");
    let text = std::fs::read_to_string(&file).unwrap();
    for (from, to) in [
        (
            "X-GNOME-Autostart-enabled=true",
            "X-GNOME-Autostart-enabled=false",
        ),
        ("Type=Application", "Type=Application\nHidden=true"),
    ] {
        std::fs::write(&file, text.replace(from, to)).unwrap();
        assert!(!is_enabled_in(&dir), "{to}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Desktop Entry spec's quoting: the path in double quotes, `"`, `` ` ``, `$` and `\`
/// backslash-escaped inside, `%` doubled; then the file's string escaping, a literal backslash
/// written `\\`.
#[test]
fn autostart_exec_quotes_spaces() {
    assert_eq!(
        exec_value(Path::new("/opt/My Apps/catav")),
        "\"/opt/My Apps/catav\""
    );
    assert_eq!(
        exec_value(Path::new("/a b\"c$d`e\\f%g")),
        "\"/a b\\\\\"c\\\\$d\\\\`e\\\\\\\\f%%g\""
    );
    // A newline in a path can't break the line.
    assert_eq!(exec_value(Path::new("/a\nb")), "\"/a\\nb\"");
    // The Windows value is the path in double quotes.
    assert_eq!(
        run_value(Path::new(r"C:\Program Files\Catav\catav-desktop.exe")),
        r#""C:\Program Files\Catav\catav-desktop.exe""#
    );
}

#[cfg(windows)]
mod windows_registry {
    use catav_desktop::autostart::{RUN_KEY, is_enabled_at, set_at};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteKeyW};
    use windows::core::PCWSTR;

    /// The Run value round-trips in the registry: `Catav` there after turning it on, gone after
    /// turning it off (twice is fine). In a key of the test's own, removed afterwards.
    #[test]
    fn autostart_run_value() {
        assert_eq!(RUN_KEY, r"Software\Microsoft\Windows\CurrentVersion\Run");
        let key = format!(r"Software\CatavTest{}", std::process::id());
        assert!(!is_enabled_at(&key));
        set_at(&key, false).unwrap();
        set_at(&key, true).unwrap();
        assert!(is_enabled_at(&key));
        set_at(&key, true).unwrap();
        set_at(&key, false).unwrap();
        assert!(!is_enabled_at(&key));
        set_at(&key, false).unwrap();
        let wide: Vec<u16> = key.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: our own scratch key, a NUL-terminated name.
        let _ = unsafe { RegDeleteKeyW(HKEY_CURRENT_USER, PCWSTR(wide.as_ptr())) };
    }
}
