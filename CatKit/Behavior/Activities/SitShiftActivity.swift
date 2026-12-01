import CoreGraphics
import Foundation

public extension Activity {
    /// Shifts its weight from side to side.
    static let sitShift = Activity(name: "sitShift", duration: 1.6, weight: 2, sleepyWeight: 2, clip: .sitShift)
}

public extension ClipID {
    static let sitShift = ClipID("sitShift")
}

public extension ClipSpec {
    /// Shifts its weight from side to side.
    static let sitShift = ClipSpec(.sitShift, mirrorsRandomly: true) { a in
        let id = ClipID.sitShift
        return Clip(id: id, duration: 1.6, keys: [
            ClipKey(0),
            ClipKey(0.4, [.bodyLean: -3, .bodyLift: 1]),
            ClipKey(0.9, [.bodyLean: 2, .bodyLift: -0.5]),
            ClipKey(1.6),
        ], loops: false)
    }
}
