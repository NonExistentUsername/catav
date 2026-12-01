import CoreGraphics
import Foundation

public extension Gesture {
    /// Wakes slowly, with a small yawn and a stretch of the shoulders.
    static let gentleWake = Gesture(name: "gentleWake", clip: .gentleWake)
}

public extension ClipID {
    static let gentleWake = ClipID("gentleWake")
}

public extension ClipSpec {
    /// Wakes slowly, with a small yawn and a stretch of the shoulders.
    static let gentleWake = ClipSpec(.gentleWake) { a in
        let id = ClipID.gentleWake
        return Clip(id: id, duration: 1.7, keys: [
            ClipKey(0, [.eyeOpen: -0.6, .earL: 0.2, .earR: 0.2]),
            ClipKey(0.5, [.eyeOpen: -0.5, .mouthOpen: 0.55, .headY: -1.5, .earL: 0.25, .earR: 0.25]),
            ClipKey(0.9, [.eyeOpen: -0.2, .mouthOpen: 0.1, .bodyLift: -2.5, .shoulderLift: -2]),
            ClipKey(1.7),
        ], loops: false)
    }
}
