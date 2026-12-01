import CoreGraphics
import Foundation

public extension Gesture {
    /// Ears go back during a delete spree.
    static let earsFlat = Gesture(name: "earsFlat",
                                  clip: ClipSpec("earsFlat") { a in
        return Clip(duration: 1.25, keys: [
            ClipKey(0),
            ClipKey(0.12, [.earL: 0.75, .earR: 0.75, .whiskers: 0.45, .pupil: -0.2, .headY: 1.5]),
            ClipKey(0.9, [.earL: 0.7, .earR: 0.7, .whiskers: 0.4, .pupil: -0.18, .headY: 1.5]),
            ClipKey(1.25),
        ])
    })
}
