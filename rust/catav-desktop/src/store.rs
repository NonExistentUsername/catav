//! What the app keeps between runs, in its config folder ([`config_dir`]: `%APPDATA%\Catav` on
//! Windows, `$XDG_CONFIG_HOME/catav` or `~/.config/catav` on Linux):
//! - `settings.json`: the module settings (`FileStorage`, UserDefaults' rules), read at start;
//! - `prefs.json`: the app's own preferences (`AppPrefs`: the anchor, Show Cat, the mirroring
//!   pause), saved when they change;
//! - `stats.json`: the typing statistics (`StatsTracker`: counts, never characters), read at
//!   start and saved every 30 s and on quit.
//!
//! Every file is replaced whole when saved (`write_atomic`: a temp file, flushed, renamed over
//! it). The statistics are the running app's: it holds an exclusive lock on `stats.json.lock`
//! while it runs, and a store without the lock (a second process) reads them but can't save. A
//! file that can't be read as what it should be is set aside as `<name>.bad` (the last one
//! kept) and the app starts fresh, so a broken file is never silently overwritten.

use catav_core::behavior::module_settings::ModuleSettings;
use catav_core::behavior::module_settings_store::ModuleSettingsStore;
use catav_shell::app::Desktop;
use catav_shell::prefs::AppPrefs;
use catav_shell::settings::{FileStorage, write_atomic};
use catav_shell::stats::StatsTracker;
use serde_json::{Map, Value};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

/// The config folder from the environment `env` on Windows (`windows`) or Linux: `%APPDATA%`'s
/// `Catav`; `$XDG_CONFIG_HOME`'s `catav` when it is an absolute path (the XDG rule), else
/// `$HOME/.config/catav`. `None` without either.
pub fn config_dir_from(windows: bool, env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let var = |key: &str| env(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    if windows {
        return var("APPDATA").map(|d| d.join("Catav"));
    }
    // XDG paths are Unix paths: absolute is a leading slash (on any host, for the tests).
    match var("XDG_CONFIG_HOME") {
        Some(dir) if dir.to_string_lossy().starts_with('/') => Some(dir.join("catav")),
        _ => var("HOME").map(|home| home.join(".config").join("catav")),
    }
}

/// This computer's config folder for the app ([`config_dir_from`] with the process's
/// environment).
pub fn config_dir() -> Option<PathBuf> {
    config_dir_from(cfg!(windows), |key| std::env::var_os(key))
}

/// The app's files in one folder.
pub struct Store {
    dir: PathBuf,
    /// The statistics' lock while this store holds it.
    stats_lock: Option<File>,
}

impl Store {
    /// The store in `dir`, made if it isn't there.
    pub fn open(dir: impl AsRef<Path>) -> io::Result<Store> {
        let dir = dir.as_ref().to_path_buf();
        fs::create_dir_all(&dir)?;
        Ok(Store {
            dir,
            stats_lock: None,
        })
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// Sets the file `name` aside as `<name>.bad`, replacing the last one; says so on stderr
    /// (its name only).
    fn set_aside(&self, name: &str) {
        let bad = format!("{name}.bad");
        match fs::rename(self.path(name), self.path(&bad)) {
            Ok(()) => eprintln!("catav-desktop: {name} couldn't be read; kept as {bad}"),
            Err(e) => eprintln!("catav-desktop: {name} couldn't be read nor set aside: {e}"),
        }
    }

    /// The module settings in `settings.json`, with what the desktop can't serve off; the
    /// defaults without the file, or with one that can't be read (set aside).
    pub fn load_settings(&self, desktop: &Desktop) -> ModuleSettings {
        let path = self.path("settings.json");
        let storage = match FileStorage::open(&path) {
            Ok(storage) => storage,
            Err(e) => {
                if e.kind() == io::ErrorKind::InvalidData {
                    self.set_aside("settings.json");
                } else {
                    eprintln!("catav-desktop: settings.json: {e}");
                }
                FileStorage::new(&path)
            }
        };
        desktop.load_settings(&storage)
    }

    /// The preferences in `prefs.json` over the desktop's defaults (each key on its own); the
    /// defaults without the file, or with one that isn't a JSON object (set aside).
    pub fn load_prefs(&self) -> AppPrefs {
        let text = match fs::read_to_string(self.path("prefs.json")) {
            Ok(text) => text,
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    eprintln!("catav-desktop: prefs.json: {e}");
                }
                return AppPrefs::desktop();
            }
        };
        if serde_json::from_str::<Map<String, Value>>(&text).is_err() {
            self.set_aside("prefs.json");
            return AppPrefs::desktop();
        }
        AppPrefs::from_json(&text, AppPrefs::desktop())
    }

    /// Saves `prefs` to `prefs.json`, whole, over what the file holds: keys this version doesn't
    /// know (a newer one's) are kept ([`AppPrefs::to_json_over`]).
    pub fn save_prefs(&self, prefs: &AppPrefs) -> io::Result<()> {
        let existing = fs::read_to_string(self.path("prefs.json")).unwrap_or_default();
        write_atomic(
            &self.path("prefs.json"),
            prefs.to_json_over(&existing).as_bytes(),
        )
    }

    /// Saves the module settings to `settings.json`, whole: the file's own values first (a
    /// switch kept for a feature this computer can't serve, an option of a newer version), the
    /// settings over them. A file that can't be read is replaced.
    pub fn save_settings(&self, desktop: &Desktop, s: &ModuleSettings) -> io::Result<()> {
        let path = self.path("settings.json");
        let mut storage = FileStorage::open(&path).unwrap_or_else(|_| FileStorage::new(&path));
        ModuleSettingsStore::save(s, &mut storage, desktop.catalog().modules());
        storage.save()
    }

    /// The statistics in `stats.json`, reading keys as the desktop does; an empty book without
    /// the file, or with one that isn't a stats file (set aside, when this store holds the
    /// lock). Takes the statistics' lock if no other process holds it; without it the book is
    /// read but [`Store::save_stats`] refuses.
    pub fn load_stats(&mut self, desktop: &Desktop) -> StatsTracker {
        if self.stats_lock.is_none() {
            self.stats_lock = self.try_lock();
        }
        let text = match fs::read_to_string(self.path("stats.json")) {
            Ok(text) => text,
            Err(e) => {
                if e.kind() != io::ErrorKind::NotFound {
                    eprintln!("catav-desktop: stats.json: {e}");
                }
                return desktop.stats();
            }
        };
        match desktop.stats_from_json(&text) {
            Some(stats) => stats,
            None => {
                if self.stats_lock.is_some() {
                    self.set_aside("stats.json");
                }
                desktop.stats()
            }
        }
    }

    /// The statistics' lock, if this process can take it now.
    fn try_lock(&self) -> Option<File> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.path("stats.json.lock"))
            .ok()?;
        match file.try_lock() {
            Ok(()) => Some(file),
            Err(TryLockError::WouldBlock) => {
                eprintln!("catav-desktop: another process has the statistics; they won't be saved");
                None
            }
            Err(TryLockError::Error(_)) => None,
        }
    }

    /// Saves `stats` to `stats.json`, whole; an error if another process holds the lock.
    pub fn save_stats(&self, stats: &StatsTracker) -> io::Result<()> {
        if self.stats_lock.is_none() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "another process has the statistics",
            ));
        }
        write_atomic(&self.path("stats.json"), stats.to_json().as_bytes())
    }

    /// Whether this store may save the statistics.
    pub fn holds_stats(&self) -> bool {
        self.stats_lock.is_some()
    }
}
