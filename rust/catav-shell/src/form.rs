//! What Settings shows and what a change to it does, with no window in it: the sections the
//! catalog generates ([`Desktop::sections`], as the Mac's Behavior tab reads `settingsOrder`),
//! the changes a control can make ([`Change`]), and [`apply`], the one path every change takes:
//! it sets the preferences or the module settings and says in [`Effects`] what the shell must do
//! about it (the cat's config, theme, size, what to save). The shell acts on the effects; this
//! does no I/O, so every shell and test sees the same rules.

use crate::app::Desktop;
use crate::bounds::bounded;
use crate::prefs::{AppPrefs, CatSize};
use crate::shortcut::Shortcut;
use catav_core::behavior::module::ModuleID;
use catav_core::behavior::module_settings::{
    ModuleSettings, SettingKind, SettingSpec, SettingValue,
};
use catav_core::platform::Platform;
use catav_draw::theme::CatTheme;

/// What Settings says in place of a feature the computer can't serve.
pub const UNAVAILABLE: &str = "Not available on this system";

/// A scene a feature can play in Settings (a ▶ beside it).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PreviewRef {
    pub id: &'static str,
    pub title: &'static str,
    /// When it happens in real life, one line.
    pub when: &'static str,
}

/// One feature in Settings › Behavior.
#[derive(Clone, PartialEq, Debug)]
pub struct Section {
    pub id: ModuleID,
    pub title: &'static str,
    pub summary: &'static str,
    /// The computer can serve it; if not, show [`UNAVAILABLE`] and no controls.
    pub available: bool,
    /// Its switch as the cat sees it: off for a feature that isn't available.
    pub on: bool,
    /// The switch as stored, which an unavailable feature keeps (a settings file may come from
    /// another computer); `None` if the person never set it.
    pub stored_on: Option<bool>,
    /// Its options as the desktop words them, in order.
    pub specs: Vec<SettingSpec>,
    pub previews: Vec<PreviewRef>,
}

impl Desktop {
    /// The Behavior tab's sections for `modules`, in the catalog's Settings order, with the
    /// desktop's options and previews.
    pub fn sections(&self, modules: &ModuleSettings) -> Vec<Section> {
        let entries = modules.entries();
        self.catalog()
            .settings_order()
            .iter()
            .map(|m| {
                let id = m.id();
                Section {
                    id,
                    title: m.title(),
                    summary: m.summary(),
                    available: self.catalog().availability().is_available(id),
                    on: modules.is_on(m.as_ref()),
                    stored_on: entries.iter().find_map(|(key, value)| match value {
                        SettingValue::Bool(on) if key == id.name() => Some(*on),
                        _ => None,
                    }),
                    specs: m.settings_on(Platform::Desktop),
                    previews: m
                        .previews_on(Platform::Desktop)
                        .iter()
                        .map(|p| PreviewRef {
                            id: p.id,
                            title: p.title,
                            when: p.when,
                        })
                        .collect(),
                }
            })
            .collect()
    }

    /// The option `name` of `module` as the desktop shows it.
    fn spec(&self, module: ModuleID, name: &str) -> Option<SettingSpec> {
        let m = self.catalog().modules().iter().find(|m| m.id() == module)?;
        m.settings_on(Platform::Desktop)
            .into_iter()
            .find(|s| s.name == name)
    }
}

/// One thing a control in Settings (or the tray, or the cat itself) changes.
#[derive(Clone, PartialEq, Debug)]
pub enum Change {
    Size(CatSize),
    Theme(CatTheme),
    ShowPopups(bool),
    /// A feature's switch.
    Module {
        id: ModuleID,
        on: bool,
    },
    /// A feature's option, by the name its spec declares.
    Spec {
        module: ModuleID,
        name: &'static str,
        value: SettingValue,
    },
    /// Forgets a feature's place (Night eyes).
    ClearLocation {
        module: ModuleID,
    },
    /// Show Cat.
    Visible(bool),
    /// Pause Typing Along.
    Paused(bool),
    /// The cat's keyboard turned out to be an ISO one: remembered.
    IsoKeyboard,
    /// The first-run window was seen.
    OnboardingDone,
    /// The chord that shows or hides the cat; `None` clears it.
    HideShortcut(Option<Shortcut>),
}

/// What the shell must do after [`apply`]: each flag is one action; none is set for a change
/// that changed nothing (an option the catalog doesn't have).
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Effects {
    /// Give the brain its config again (`Desktop::brain_config`).
    pub config: bool,
    /// Give the renderer the theme.
    pub theme: bool,
    /// Give the cat the pop-ups switch.
    pub popups: bool,
    /// Resize the cat's window to `prefs.size`.
    pub size: bool,
    /// Work out whether it's bedtime now.
    pub bedtime: bool,
    /// The cat's keyboard takes `prefs.iso_keyboard`'s shape.
    pub layout: bool,
    /// Show or hide the cat.
    pub visible: Option<bool>,
    /// Register the hide shortcut again (`prefs.hide_shortcut`).
    pub shortcut: bool,
    pub save_prefs: bool,
    pub save_settings: bool,
    /// Read the senses at once (a switch or an option may have turned one on or off).
    pub senses: bool,
}

/// Makes `change` in `prefs` or `modules`, and says what else it takes. An option the desktop
/// doesn't show, of the wrong type or beyond ±1e9, changes nothing.
pub fn apply(
    desktop: &Desktop,
    prefs: &mut AppPrefs,
    modules: &mut ModuleSettings,
    change: &Change,
) -> Effects {
    let mut e = Effects::default();
    match change {
        Change::Size(size) => {
            prefs.size = *size;
            e.size = true;
            e.save_prefs = true;
        }
        Change::Theme(theme) => {
            prefs.theme = *theme;
            e.theme = true;
            e.save_prefs = true;
        }
        Change::ShowPopups(on) => {
            prefs.show_key_popups = *on;
            e.popups = true;
            e.save_prefs = true;
        }
        Change::Module { id, on } => {
            let switchable = desktop
                .catalog()
                .modules()
                .iter()
                .any(|m| m.id() == *id && m.switchable());
            if switchable {
                modules.set_on(*id, *on);
                e.module_changed(*id);
            }
        }
        Change::Spec {
            module,
            name,
            value,
        } => {
            if let Some(spec) = desktop.spec(*module, name)
                && fits(&spec, *value)
            {
                modules.set_spec(&spec, *value);
                e.module_changed(*module);
            }
        }
        Change::ClearLocation { module } => {
            let place = desktop
                .catalog()
                .modules()
                .iter()
                .find(|m| m.id() == *module)
                .and_then(|m| {
                    m.settings_on(Platform::Desktop)
                        .into_iter()
                        .find(|s| matches!(s.kind, SettingKind::Location { .. }))
                });
            if let Some(spec) = place {
                modules.clear_location(&spec);
                e.module_changed(*module);
            }
        }
        Change::Visible(on) => {
            prefs.cat_visible = *on;
            e.visible = Some(*on);
            e.save_prefs = true;
        }
        Change::Paused(on) => {
            prefs.mirroring_paused = *on;
            e.config = true;
            e.save_prefs = true;
        }
        Change::IsoKeyboard => {
            prefs.iso_keyboard = true;
            e.layout = true;
            e.save_prefs = true;
        }
        Change::OnboardingDone => {
            prefs.onboarding_done = true;
            e.save_prefs = true;
        }
        Change::HideShortcut(shortcut) => {
            prefs.hide_shortcut = *shortcut;
            e.shortcut = true;
            e.save_prefs = true;
        }
    }
    e
}

impl Effects {
    /// A feature's switch or option changed: the brain's config, the file, the senses, and
    /// bedtime if it is Sleep's.
    fn module_changed(&mut self, module: ModuleID) {
        self.config = true;
        self.save_settings = true;
        self.senses = true;
        self.bedtime |= module == ModuleID::SLEEP;
    }
}

/// Whether `value` is one `spec` takes: its type, and a number within ±1e9.
fn fits(spec: &SettingSpec, value: SettingValue) -> bool {
    match (spec.default_value, value) {
        (SettingValue::Bool(_), SettingValue::Bool(_)) => true,
        (SettingValue::Number(_), SettingValue::Number(n)) => bounded(n).is_some(),
        _ => false,
    }
}
