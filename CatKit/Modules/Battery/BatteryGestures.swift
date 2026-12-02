import CoreGraphics
import Foundation

public extension Gesture {
    /// The charger goes in: ears up, eyes wide, a small lift.
    static let perkUp = Gesture(name: "perkUp", priority: .ambient, clip: ClipSpec("perkUp") { _ in
        Clip(duration: 1.0, keys: [
            ClipKey(0),
            ClipKey(0.15, [.earL: -0.4, .earR: -0.4, .eyeOpen: 0.3, .pupil: 0.2, .bodyLift: -1.8, .headY: -1]),
            ClipKey(0.6, [.earL: -0.35, .earR: -0.35, .eyeOpen: 0.25, .bodyLift: -1.2, .headY: -0.6]),
            ClipKey(1.0),
        ])
    })
}
