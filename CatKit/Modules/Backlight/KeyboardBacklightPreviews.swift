import Foundation

public extension KeyboardBacklightModule {
    /// Sync follows a slow sweep from dim to bright, as if the brightness keys were pressed; Custom
    /// stays at the person's level; Off is shown at full.
    var previews: [Preview] {
        let sweep = (0...7).map { i in
            PreviewStep.send(KeyboardBacklightChanged(level: 0.15 + 0.85 * Double(i) / 7), at: 0.3 + 0.5 * Double(i))
        }
        return [Preview(id: "glow", title: String(localized: "The glow"),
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
