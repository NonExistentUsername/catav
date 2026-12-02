//! `Modules/Battery/BatteryModule.swift`.

use super::battery_fact::{BatteryProjection, PlugInRule};
use super::charging_bolt::ChargingBolt;
use crate::behavior::behavior_preview::BehaviorPreview;
use crate::behavior::catalog_builder::CatalogBuilder;
use crate::behavior::modes::mode_tree::ModeSpec;
use crate::behavior::module::{BehaviorModule, ModuleID};

impl ModuleID {
    pub const BATTERY: ModuleID = ModuleID::new("battery");
}

/// The laptop's battery: the cat droops when it runs low, flops when it's nearly empty, and perks
/// up when the charger goes in. Nothing on a Mac without a battery.
#[derive(Clone, Copy, Debug)]
pub struct BatteryModule;

impl BehaviorModule for BatteryModule {
    fn id(&self) -> ModuleID {
        ModuleID::BATTERY
    }

    fn title(&self) -> &'static str {
        "Battery"
    }

    fn summary(&self) -> &'static str {
        "Droops when your battery runs low; perks up when plugged in."
    }

    fn previews(&self) -> Vec<BehaviorPreview> {
        super::battery_previews::previews()
    }

    fn register(&self, catalog: &mut CatalogBuilder) {
        catalog.add_projection(BatteryProjection);
        catalog.add_mode(ModeSpec::battery_low());
        catalog.add_mode(ModeSpec::battery_flat());
        catalog.add_reaction(PlugInRule);
        catalog.add_prop(ChargingBolt);
    }
}
