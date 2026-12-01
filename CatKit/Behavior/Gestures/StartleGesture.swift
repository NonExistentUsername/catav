import CoreGraphics
import Foundation

public extension Gesture {
    /// Jolts awake when a key wakes it.
    static let startle = Gesture(name: "startle", clip: .startle)
}

public extension ClipID {
    static let startle = ClipID("startle")
}

public extension ClipSpec {
    /// Jolts awake when a key wakes it.
    static let startle = ClipSpec(.startle) { a in
        let id = ClipID.startle
        return Clip(id: id, duration: 0.55, keys: [
            ClipKey(0),
            ClipKey(0.08, [.bodyLift: -4, .eyeOpen: 0.28, .pupil: 0.55, .earL: -0.4, .earR: -0.4, .whiskers: -0.2]),
            ClipKey(0.25, [.bodyLift: -1.5, .eyeOpen: 0.2, .pupil: 0.45, .earL: -0.3, .earR: -0.3]),
            ClipKey(0.55),
        ], loops: false)
    }
}
