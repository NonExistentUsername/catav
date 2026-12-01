import CoreGraphics
import Foundation

public extension Activity {
    /// Glances one way, then the other.
    static let lookAround = Activity(name: "lookAround", duration: 2.6, weight: 3, sleepyWeight: 3, clip: .lookAround)
}

public extension ClipID {
    static let lookAround = ClipID("lookAround")
}

public extension ClipSpec {
    /// Glances one way, then the other.
    static let lookAround = ClipSpec(.lookAround, mirrorsRandomly: true) { a in
        let id = ClipID.lookAround
        return Clip(id: id, duration: 2.6, keys: [
            ClipKey(0),
            ClipKey(0.35, [.gazeX: -1, .headTilt: -0.09, .headX: -2]),
            ClipKey(1.0, [.gazeX: -1, .headTilt: -0.09, .headX: -2]),
            ClipKey(1.45, [.gazeX: 1, .gazeY: -0.35, .headTilt: 0.08, .headX: 2]),
            ClipKey(2.05, [.gazeX: 1, .gazeY: -0.35, .headTilt: 0.08, .headX: 2]),
            ClipKey(2.6),
        ], loops: false)
    }
}
