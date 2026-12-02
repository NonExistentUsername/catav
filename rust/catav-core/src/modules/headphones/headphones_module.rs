//! `Modules/Headphones/HeadphonesModule.swift`.

use super::headphones_fact::HeadphonesProjection;
use super::headphones_motion_layer::HeadphonesMotionLayer;
use super::headphones_prop::HeadphonesProp;
use super::put_on_headphones::PutOnHeadphonesRule;
use crate::animation::animation_layer::LayerSpec;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::module::{BehaviorModule, ModuleID};

impl ModuleID {
    pub const HEADPHONES: ModuleID = ModuleID::new("headphones");
}

/// Headphones: the cat wears the theme's headphones while the person wears theirs.
#[derive(Clone, Copy, Debug)]
pub struct HeadphonesModule;

impl BehaviorModule for HeadphonesModule {
    fn id(&self) -> ModuleID {
        ModuleID::HEADPHONES
    }

    fn title(&self) -> &'static str {
        "Headphones"
    }

    fn summary(&self) -> &'static str {
        "Puts on headphones when you're wearing yours."
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::headphones_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(HeadphonesProjection);
        catalog.add_prop(HeadphonesProp);
        catalog.add_reaction(PutOnHeadphonesRule);
        catalog.add_layer_after(
            LayerSpec::new("headphonesMotion", |_, _| {
                Box::new(HeadphonesMotionLayer::default())
            }),
            "props",
        );
    }
}
