import CoreGraphics
import Foundation

public extension Gesture {
    /// Happy to see you: ears up, eyes bright, a small hop, then a slow blink.
    static let welcomeBack = Gesture(name: "welcomeBack", priority: .attention, clip: ClipSpec("welcomeBack") { _ in
        Clip(duration: 1.6, keys: [
            ClipKey(0),
            ClipKey(0.15, [.earL: -0.4, .earR: -0.4, .eyeOpen: 0.25, .pupil: 0.25, .gazeY: -0.4]),
            ClipKey(0.32, [.earL: -0.4, .earR: -0.4, .eyeOpen: 0.25, .pupil: 0.25, .bodyLift: -3, .headY: -1.5, .gazeY: -0.4]),
            ClipKey(0.55, [.earL: -0.35, .earR: -0.35, .eyeOpen: 0.2, .bodyLift: 0.6, .gazeY: -0.4]),
            ClipKey(0.75, [.earL: -0.3, .earR: -0.3, .gazeY: -0.4]),
            ClipKey(1.0, [.earL: -0.25, .earR: -0.25, .eyeOpen: -0.9, .eyeSmile: 0.5, .gazeY: -0.4]),
            ClipKey(1.3, [.earL: -0.2, .earR: -0.2, .eyeOpen: -0.6, .eyeSmile: 0.45]),
            ClipKey(1.6),
        ])
    })
}
