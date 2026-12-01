import CoreGraphics
import Foundation

public extension Gesture {
    /// Squashes a little on landing after being carried.
    static let landing = Gesture(name: "landing", clip: .landing)
}

public extension ClipID {
    static let landing = ClipID("landing")
}

public extension ClipSpec {
    /// Squashes a little on landing after being carried.
    static let landing = ClipSpec(.landing) { a in
        let id = ClipID.landing
        return Clip(id: id, duration: 0.42, keys: [
            ClipKey(0),
            ClipKey(0.06, [.bodySquash: 0.28, .bodyLift: 2.2, .earL: 0.15, .earR: 0.15]),
            ClipKey(0.42),
        ], loops: false)
    }
}
