import CoreGraphics
import Foundation

public extension Activity {
    /// A slow, contented blink.
    static let slowBlink = Activity(name: "slowBlink", weight: 2, sleepyWeight: 2,
                                    clip: ClipSpec("slowBlink") { a in
        return Clip(duration: 1.8, keys: [
            ClipKey(0),
            ClipKey(0.6, [.eyeOpen: -0.94, .eyeSmile: 0.45, .headTilt: 0.05, .earL: 0.08, .earR: 0.08]),
            ClipKey(1.0, [.eyeOpen: -0.94, .eyeSmile: 0.45, .headTilt: 0.05, .earL: 0.08, .earR: 0.08]),
            ClipKey(1.8),
        ])
    })
}
