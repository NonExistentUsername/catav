//! The standard module list and Settings' order. Activities are picked, layers placed and props
//! reported in registration order, so the list must keep this order exactly (the golden traces
//! pin it); Settings shows the features in an order of their own.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;

#[test]
fn standard_modules_are_in_registration_order() {
    let ids: Vec<&str> = BehaviorCatalog::standard_modules()
        .iter()
        .map(|m| m.id().name())
        .collect();
    assert_eq!(
        ids,
        [
            "core",
            "sleep",
            "idleLife",
            "petting",
            "reactions",
            "breakReminders",
            "popcorn",
            "headphones",
            "christmas",
            "newYear",
            "dozing",
            "keyboardBacklight",
            "routines",
            "welcomeBack",
            "nightEyes",
            "battery",
            "music"
        ]
    );
}

/// Settings › Behavior's order: the switchable features, ranked by
/// `BehaviorCatalog::SETTINGS_RANKING`, not in the catalog's own order.
#[test]
fn settings_order_is_ranked() {
    let ids: Vec<&str> = BehaviorCatalog::standard()
        .settings_order()
        .iter()
        .map(|m| m.id().name())
        .collect();
    assert_eq!(
        ids,
        [
            "sleep",
            "routines",
            "welcomeBack",
            "idleLife",
            "petting",
            "reactions",
            "dozing",
            "breakReminders",
            "popcorn",
            "headphones",
            "music",
            "battery",
            "keyboardBacklight",
            "nightEyes",
            "christmas",
            "newYear"
        ]
    );
}
