//! The standard module list (no Swift test file: Review Focus 3). Activities are picked, layers
//! placed and props reported in registration order, so the list must keep Swift's order exactly.

use catav_core::behavior::behavior_catalog::BehaviorCatalog;

#[test]
fn standard_modules_in_swift_order() {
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
