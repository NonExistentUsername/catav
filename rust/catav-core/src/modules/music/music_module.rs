//! `Modules/Music/MusicModule.swift`.

use super::listening_modes::MusicBobLayer;
use super::music_fact::MusicProjection;
use crate::animation::animation_layer::LayerSpec;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::mode_tree::ModeSpec;
use crate::behavior::module::{BehaviorModule, ModuleID};

impl ModuleID {
    pub const MUSIC: ModuleID = ModuleID::new("music");
}

/// Music: while a music app (or a browser, with no video and no call) plays, the cat bobs along
/// when it isn't typing; with headphones on, it closes its eyes and sways.
#[derive(Clone, Copy, Debug)]
pub struct MusicModule;

impl BehaviorModule for MusicModule {
    fn id(&self) -> ModuleID {
        ModuleID::MUSIC
    }

    fn title(&self) -> &'static str {
        "Music"
    }

    fn summary(&self) -> &'static str {
        "Bobs along when music plays."
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::music_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(MusicProjection);
        catalog.add_mode(ModeSpec::listening());
        catalog.add_mode(ModeSpec::listening_with_headphones());
        catalog.add_layer_after(
            LayerSpec::new("musicBob", |_, _| Box::new(MusicBobLayer::default())),
            "modePose",
        );
    }
}
