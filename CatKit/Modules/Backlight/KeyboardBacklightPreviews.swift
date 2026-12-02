import Foundation

public extension KeyboardBacklightModule {
    /// Sync follows the scene's readings: a slow cycle from dim to bright and back (8 s), as if the
    /// brightness keys were pressed, every half second for ten minutes, so choosing Sync while it
    /// plays picks it up at once. Custom stays at the person's level; Off is shown at full.
    var previews: [BehaviorPreview] {
        let sweep = (0..<1200).map { k in
            let phase = Double(k % 16)
            let u = phase <= 8 ? phase / 8 : (16 - phase) / 8
            return PreviewStep.send(KeyboardBacklightChanged(level: 0.15 + 0.85 * u), at: 0.3 + 0.5 * Double(k))
        }
        return [BehaviorPreview(id: "glow", title: String(localized: "The glow"),
                        when: String(localized: "With Sync it follows your Mac’s keyboard; with Custom it stays at your level."),
                        setup: { c in
                            if c.modules[KeyboardBacklightModule.mode] == 1 {
                                c.modules[KeyboardBacklightModule.mode] = 2
                                c.modules[KeyboardBacklightModule.brightness] = 1
                            }
                        },
                        steps: sweep + PreviewStep.type("glow", from: 1.5, every: 0.3),
                        length: 8, shows: [.prop(.keyboardBacklight)])]
    }
}
