import CoreGraphics
import Foundation

public extension Gesture {
    /// Squashes a little on landing after being carried.
    static let landing = Gesture(name: "landing",
                                 clip: ClipSpec("landing") { a in
        return Clip(duration: 0.42, keys: [
            ClipKey(0),
            ClipKey(0.06, [.bodySquash: 0.28, .bodyLift: 2.2, .earL: 0.15, .earR: 0.15]),
            ClipKey(0.42),
        ])
    })
}
