//! Launch at login ("Open at login" in Settings' General tab, the Mac's `LoginItem`): the OS's
//! own state, no preference of ours.
//!
//! - **Windows:** the value `Catav` = `"<current_exe>"` (quoted) in
//!   `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//! - **Linux:** `$XDG_CONFIG_HOME/autostart/catav.desktop` (else `~/.config/autostart/`), a
//!   Desktop Entry whose `Exec=` is the current executable, quoted as the spec asks.
//!
//! Settings reads [`is_enabled`] each time General opens. Everything that writes takes the place
//! to write to ([`set_in`], [`set_at`]) so the tests use a folder or a key of their own and never
//! the person's real ones.

use std::io;
use std::path::Path;

/// Settings' "Open at login", behind a trait so its tests stand in for the OS.
pub trait LoginItem {
    /// Whether the app opens at login now.
    fn is_enabled(&mut self) -> bool;
    /// Turns it on or off.
    fn set(&mut self, on: bool) -> io::Result<()>;
}

/// The OS's login item: [`is_enabled`] and [`set`].
pub struct OsLoginItem;

impl LoginItem for OsLoginItem {
    fn is_enabled(&mut self) -> bool {
        is_enabled()
    }

    fn set(&mut self, on: bool) -> io::Result<()> {
        set(on)
    }
}

// MARK: - Linux: an XDG autostart entry

/// The autostart entry's name inside `autostart/`.
const ENTRY: &str = "catav.desktop";

/// `exe` as the Desktop Entry spec's `Exec=` value, written in the file: in double quotes, with
/// `"`, `` ` ``, `$` and `\` backslash-escaped inside; `%` doubled (a field code otherwise);
/// then the file's string escaping, where every backslash is written `\\` (and a newline `\n`).
pub fn exec_value(exe: &Path) -> String {
    let mut quoted = String::from("\"");
    for c in exe.to_string_lossy().chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(c);
            }
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    let mut out = String::new();
    for c in quoted.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

/// The autostart entry's text for `exe`.
pub fn entry(exe: &Path) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Catav\nExec={}\nX-GNOME-Autostart-enabled=true\n",
        exec_value(exe)
    )
}

/// Whether the entry in `dir` (the config folder, holding `autostart/`) is there and not turned
/// off by `Hidden=true` or `X-GNOME-Autostart-enabled=false`.
pub fn is_enabled_in(dir: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(dir.join("autostart").join(ENTRY)) else {
        return false;
    };
    !text
        .lines()
        .map(str::trim)
        .any(|l| l == "Hidden=true" || l == "X-GNOME-Autostart-enabled=false")
}

/// Writes the entry for the current executable into `dir`'s `autostart/` (`on`), or removes it.
/// Removing what isn't there is fine.
pub fn set_in(dir: &Path, on: bool) -> io::Result<()> {
    let file = dir.join("autostart").join(ENTRY);
    if !on {
        return match std::fs::remove_file(&file) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe()?;
    std::fs::create_dir_all(dir.join("autostart"))?;
    // Beside it, then renamed in: a login never reads half an entry.
    let tmp = file.with_extension("desktop.tmp");
    std::fs::write(&tmp, entry(&exe))?;
    std::fs::rename(&tmp, &file)
}

/// `$XDG_CONFIG_HOME` if it is an absolute path, else `~/.config`.
#[cfg(not(windows))]
fn config_home() -> Option<std::path::PathBuf> {
    let var = |name| std::env::var_os(name).map(std::path::PathBuf::from);
    var("XDG_CONFIG_HOME")
        .filter(|p| p.is_absolute())
        .or_else(|| {
            var("HOME")
                .filter(|p| p.is_absolute())
                .map(|h| h.join(".config"))
        })
}

/// Whether the app opens at login.
#[cfg(not(windows))]
pub fn is_enabled() -> bool {
    config_home().is_some_and(|dir| is_enabled_in(&dir))
}

/// Turns launch at login on or off.
#[cfg(not(windows))]
pub fn set(on: bool) -> io::Result<()> {
    let dir = config_home().ok_or_else(|| io::Error::other("no config folder"))?;
    set_in(&dir, on)
}

// MARK: - Windows: the Run key

/// The Run key's path under `HKEY_CURRENT_USER`.
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The value's name.
pub const RUN_VALUE: &str = "Catav";

/// The Run value for `exe`: its path in double quotes (a path with spaces).
pub fn run_value(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// Whether the app opens at login.
#[cfg(windows)]
pub fn is_enabled() -> bool {
    is_enabled_at(RUN_KEY)
}

/// Turns launch at login on or off.
#[cfg(windows)]
pub fn set(on: bool) -> io::Result<()> {
    set_at(RUN_KEY, on)
}

/// Whether `Catav` is a value of `HKCU\<subkey>`.
#[cfg(windows)]
pub fn is_enabled_at(subkey: &str) -> bool {
    win::value_exists(subkey, RUN_VALUE)
}

/// Sets `Catav` = the quoted current executable in `HKCU\<subkey>` (`on`), or removes the value.
#[cfg(windows)]
pub fn set_at(subkey: &str, on: bool) -> io::Result<()> {
    if on {
        let exe = std::env::current_exe()?;
        win::set_value(subkey, RUN_VALUE, &run_value(&exe))
    } else {
        win::delete_value(subkey, RUN_VALUE)
    }
}

#[cfg(windows)]
mod win {
    use std::io;
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ,
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW,
    };
    use windows::core::PCWSTR;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn check(e: WIN32_ERROR) -> io::Result<()> {
        if e == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(e.0 as i32))
        }
    }

    /// An open key, closed when dropped.
    struct Key(HKEY);

    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: the handle was opened here and is closed once.
            let _ = unsafe { RegCloseKey(self.0) };
        }
    }

    fn open(subkey: &str, create: bool) -> io::Result<Key> {
        let path = wide(subkey);
        let mut key = HKEY::default();
        // SAFETY: the path and the out handle are ours and live through the call.
        let status = unsafe {
            if create {
                RegCreateKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(path.as_ptr()),
                    None,
                    PCWSTR::null(),
                    REG_OPTION_NON_VOLATILE,
                    KEY_SET_VALUE | KEY_QUERY_VALUE,
                    None,
                    &mut key,
                    None,
                )
            } else {
                RegOpenKeyExW(
                    HKEY_CURRENT_USER,
                    PCWSTR(path.as_ptr()),
                    None,
                    KEY_SET_VALUE | KEY_QUERY_VALUE,
                    &mut key,
                )
            }
        };
        check(status).map(|()| Key(key))
    }

    pub fn value_exists(subkey: &str, name: &str) -> bool {
        let Ok(key) = open(subkey, false) else {
            return false;
        };
        let name = wide(name);
        // SAFETY: the key is open and the name lives through the call; nothing is read out.
        let status =
            unsafe { RegQueryValueExW(key.0, PCWSTR(name.as_ptr()), None, None, None, None) };
        status == ERROR_SUCCESS
    }

    pub fn set_value(subkey: &str, name: &str, text: &str) -> io::Result<()> {
        let key = open(subkey, true)?;
        let name = wide(name);
        let data: Vec<u8> = wide(text).iter().flat_map(|u| u.to_le_bytes()).collect();
        // SAFETY: the key is open; the name and data live through the call.
        check(unsafe { RegSetValueExW(key.0, PCWSTR(name.as_ptr()), None, REG_SZ, Some(&data)) })
    }

    pub fn delete_value(subkey: &str, name: &str) -> io::Result<()> {
        let key = match open(subkey, false) {
            Ok(key) => key,
            // No such key: no such value.
            Err(e) if e.raw_os_error() == Some(ERROR_FILE_NOT_FOUND.0 as i32) => return Ok(()),
            Err(e) => return Err(e),
        };
        let name = wide(name);
        // SAFETY: the key is open and the name lives through the call.
        match unsafe { RegDeleteValueW(key.0, PCWSTR(name.as_ptr())) } {
            e if e == ERROR_FILE_NOT_FOUND => Ok(()),
            e => check(e),
        }
    }
}
