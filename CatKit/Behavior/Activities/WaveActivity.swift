import CoreGraphics
import Foundation

public extension Activity {
    /// Waves hello (onboarding). Only on request, and it doesn't wake the cat.
    static let wave = Activity(name: "wave", duration: 2.2, weight: 0, sleepyWeight: 0, wakes: false, clip: .wave)
}

public extension ClipID {
    static let wave = ClipID("wave")
}

public extension ClipSpec {
    /// Waves hello (onboarding). Only on request, and it doesn't wake the cat.
    static let wave = ClipSpec(.wave) { a in
        let id = ClipID.wave
        let hi = a.eyeR(139, 66), lo = a.eyeR(134, 73)
        return Clip(id: id, duration: 2.2, keys: [
            ClipKey(0),
            ClipKey(0.35, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.08, .earR: -0.1], pawR: hi),
            ClipKey(0.6, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.06], pawR: lo),
            ClipKey(0.85, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.08], pawR: hi),
            ClipKey(1.1, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.06], pawR: lo),
            ClipKey(1.35, [.pawRWeight: 1, .eyeOpen: 0.1, .headTilt: 0.08], pawR: hi),
            ClipKey(1.8, [.pawRWeight: 1, .headTilt: 0.04], pawR: a.eyeR(128, 78)),
            ClipKey(2.2),
        ], loops: false)
    }
}
