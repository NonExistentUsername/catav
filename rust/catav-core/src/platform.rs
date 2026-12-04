//! Which computer the cat lives on (phase 4: not in Swift), and what that computer can serve. The
//! core stays free of platform code: a shell says which it is, and the core words its Settings,
//! picks the shortcut modifier and reads AltGr text by it.

use crate::behavior::module::ModuleID;
use crate::input::key_event::ModifierSet;
use std::collections::BTreeSet;

/// The app the cat runs in: the Mac's, or the Windows and Linux desktop's. The Mac is the
/// default, so everything a shell doesn't say stays as the Mac has it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Platform {
    #[default]
    Mac,
    Desktop,
}

impl Platform {
    /// The modifier Copy, Paste and Save are typed with: ⌘ on the Mac, Ctrl on Windows and Linux
    /// (`BrainConfig::shortcut_modifier`).
    pub fn shortcut_modifier(self) -> ModifierSet {
        match self {
            Platform::Mac => ModifierSet::COMMAND,
            Platform::Desktop => ModifierSet::CONTROL,
        }
    }

    /// The text for this platform: `mac` on the Mac, `desktop` on Windows and Linux. For the
    /// words Settings shows that name the computer ("this Mac", "this computer") or its keys
    /// ("⌘C", "Ctrl+C").
    pub fn pick(self, mac: &'static str, desktop: &'static str) -> &'static str {
        match self {
            Platform::Mac => mac,
            Platform::Desktop => desktop,
        }
    }
}

/// Which switchable features this computer can serve. A feature whose sense the shell can't
/// read (the desktop has no keyboard backlight, video or music sense in phase 4) is
/// unavailable: it reads as off however it is switched (`ModuleSettings::is_on`), and Settings
/// says it isn't available on this system. Everything is available on the Mac.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Availability {
    unavailable: BTreeSet<ModuleID>,
}

impl Availability {
    /// Every feature.
    pub fn all() -> Availability {
        Availability::default()
    }

    /// Every feature but `unavailable`.
    pub fn without(unavailable: impl IntoIterator<Item = ModuleID>) -> Availability {
        Availability {
            unavailable: unavailable.into_iter().collect(),
        }
    }

    pub fn is_available(&self, id: ModuleID) -> bool {
        self.unavailable.is_empty() || !self.unavailable.contains(&id)
    }

    /// The features this computer can't serve, by name.
    pub fn unavailable(&self) -> impl Iterator<Item = ModuleID> + '_ {
        self.unavailable.iter().copied()
    }
}
