//! `Modules/Reactions/ReactionsModule.swift`.

use super::copy_chip::{CopyChip, PasteRipple};
use super::delete_spree_rule::DeleteSpreeRule;
use super::enter_tap_rule::EnterTapRule;
use super::shortcut_rules::{CapsShoutRule, CopyPasteRule, HeldKeyRule, SaveRule};
use super::shortcuts::ShortcutsProjection;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::module::{BehaviorModule, ModuleID};
use crate::behavior::module_settings::{SettingKey, SettingSpec};
use crate::platform::Platform;

impl ModuleID {
    pub const REACTIONS: ModuleID = ModuleID::new("reactions");
}

/// Quick reactions to how the person types: a nod at Return, ears flat after a delete spree.
#[derive(Clone, Copy, Debug)]
pub struct ReactionsModule;

impl ReactionsModule {
    pub const COPY_PASTE: SettingKey<bool> =
        SettingKey::new(ModuleID::REACTIONS, "copyPaste", true);
    pub const SAVE: SettingKey<bool> = SettingKey::new(ModuleID::REACTIONS, "save", true);
    pub const HELD_KEY: SettingKey<bool> = SettingKey::new(ModuleID::REACTIONS, "heldKey", true);
    pub const CAPS_LOCK: SettingKey<bool> = SettingKey::new(ModuleID::REACTIONS, "capsLock", true);
}

impl BehaviorModule for ReactionsModule {
    fn id(&self) -> ModuleID {
        ModuleID::REACTIONS
    }

    fn title(&self) -> &'static str {
        "Reactions to typing"
    }

    fn summary(&self) -> &'static str {
        "Ears forward when you're in the zone, flattened after a run of deletes."
    }

    fn settings(&self) -> Vec<SettingSpec> {
        vec![
            SettingSpec::toggle(Self::COPY_PASTE, "Copy and paste"),
            SettingSpec::toggle(Self::SAVE, "Save"),
            SettingSpec::toggle(Self::HELD_KEY, "Held keys"),
            SettingSpec::toggle(Self::CAPS_LOCK, "Caps Lock"),
        ]
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        self.previews_on(Platform::Mac)
    }

    fn previews_on(&self, platform: Platform) -> Vec<BehaviorPreview> {
        super::reactions_previews::previews(platform)
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_reaction(EnterTapRule);
        catalog.add_reaction(DeleteSpreeRule);
        catalog.add_projection(ShortcutsProjection);
        catalog.add_reaction(CopyPasteRule);
        catalog.add_reaction(SaveRule);
        catalog.add_reaction(HeldKeyRule);
        catalog.add_reaction(CapsShoutRule);
        catalog.add_prop(CopyChip);
        catalog.add_prop(PasteRipple);
    }
}
