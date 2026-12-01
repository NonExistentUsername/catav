import CoreGraphics
import Foundation

public extension Gesture {
    /// A small nod as the Return key goes down.
    static let enterTap = Gesture(name: "enterTap", clip: .enterTap)
}

public extension ClipID {
    static let enterTap = ClipID("enterTap")
}

public extension ClipSpec {
    /// A small nod as the Return key goes down.
    static let enterTap = ClipSpec(.enterTap) { a in
        let id = ClipID.enterTap
        return Clip(id: id, duration: 0.32, keys: [
            ClipKey(0),
            ClipKey(0.07, [.bodyLift: 1.8, .headY: 1.2, .earL: -0.1, .earR: -0.1]),
            ClipKey(0.32),
        ], loops: false)
    }
}
