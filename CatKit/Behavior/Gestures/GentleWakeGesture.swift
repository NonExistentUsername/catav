import CoreGraphics
import Foundation

public extension Gesture {
    /// Wakes slowly, with a small yawn and a stretch of the shoulders.
    static let gentleWake = Gesture(name: "gentleWake",
                                    clip: ClipSpec("gentleWake") { a in
        return Clip(duration: 1.7, keys: [
            ClipKey(0, [.eyeOpen: -0.6, .earL: 0.2, .earR: 0.2]),
            ClipKey(0.5, [.eyeOpen: -0.5, .mouthOpen: 0.55, .headY: -1.5, .earL: 0.25, .earR: 0.25]),
            ClipKey(0.9, [.eyeOpen: -0.2, .mouthOpen: 0.1, .bodyLift: -2.5, .shoulderLift: -2]),
            ClipKey(1.7),
        ])
    })
}
