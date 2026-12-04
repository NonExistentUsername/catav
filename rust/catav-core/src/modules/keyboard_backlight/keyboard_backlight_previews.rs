//! `Modules/Backlight/KeyboardBacklightPreviews.swift`.

use super::keyboard_backlight_changed::KeyboardBacklightChanged;
use super::keyboard_backlight_module::KeyboardBacklightModule;
use crate::behavior::behavior_preview::{BehaviorPreview, PreviewStep, PreviewTarget};
use crate::behavior::props::PropID;
use crate::platform::Platform;

/// `KeyboardBacklightModule`'s previews. Sync follows the scene's readings: a slow cycle from dim
/// to bright and back (8 s), as if the brightness keys were pressed, every half second for ten
/// minutes, so choosing Sync while it plays picks it up at once. Custom stays at the person's
/// level; Off is shown at full.
pub(super) fn previews(platform: Platform) -> Vec<BehaviorPreview> {
    let mut steps: Vec<PreviewStep> = (0..1200)
        .map(|k: i64| {
            let phase = (k % 16) as f64;
            let u = if phase <= 8.0 {
                phase / 8.0
            } else {
                (16.0 - phase) / 8.0
            };
            PreviewStep::send(
                KeyboardBacklightChanged {
                    level: Some(0.15 + 0.85 * u),
                },
                0.3 + 0.5 * k as f64,
            )
        })
        .collect();
    steps.extend(PreviewStep::type_text("glow", 1.5, 0.3));
    vec![
        BehaviorPreview::new(
            "glow",
            "The glow",
            platform.pick(
                "With Sync it follows your Mac’s keyboard; with Custom it stays at your level.",
                "With Sync it follows your computer’s keyboard; with Custom it stays at your level.",
            ),
            8.0,
            vec![PreviewTarget::prop(PropID::KEYBOARD_BACKLIGHT, None)],
        )
        .with_setup(|c| {
            if c.modules.get(KeyboardBacklightModule::MODE) == 1.0 {
                c.modules.set(KeyboardBacklightModule::MODE, 2.0);
                c.modules.set(KeyboardBacklightModule::BRIGHTNESS, 1.0);
            }
        })
        .with_steps(steps),
    ]
}
