import CoreGraphics
import Foundation

public extension Activity {
    /// A slow, contented blink.
    static let slowBlink = Activity(name: "slowBlink", duration: 1.8, weight: 2, sleepyWeight: 2, clip: .slowBlink)
}

public extension ClipID {
    static let slowBlink = ClipID("slowBlink")
}

public extension ClipSpec {
    /// A slow, contented blink.
    static let slowBlink = ClipSpec(.slowBlink) { a in
        let id = ClipID.slowBlink
        return Clip(id: id, duration: 1.8, keys: [
            ClipKey(0),
            ClipKey(0.6, [.eyeOpen: -0.94, .eyeSmile: 0.45, .headTilt: 0.05, .earL: 0.08, .earR: 0.08]),
            ClipKey(1.0, [.eyeOpen: -0.94, .eyeSmile: 0.45, .headTilt: 0.05, .earL: 0.08, .earR: 0.08]),
            ClipKey(1.8),
        ], loops: false)
    }
}
