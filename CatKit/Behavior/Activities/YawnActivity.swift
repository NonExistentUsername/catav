import CoreGraphics
import Foundation

public extension Activity {
    /// A wide yawn; likelier when drowsy or at bedtime.
    static let yawn = Activity(name: "yawn", duration: 2.5, weight: 1, sleepyWeight: 3, clip: .yawn)
}

public extension ClipID {
    static let yawn = ClipID("yawn")
}

public extension ClipSpec {
    /// A wide yawn; likelier when drowsy or at bedtime.
    static let yawn = ClipSpec(.yawn) { a in
        let id = ClipID.yawn
        let wide: [PoseChannel: CGFloat] = [.mouthOpen: 1, .eyeOpen: -0.95, .eyeSmile: 0.4, .headY: -4, .earL: 0.45, .earR: 0.45, .whiskers: 0.45]
        return Clip(id: id, duration: 2.5, keys: [
            ClipKey(0),
            ClipKey(0.7, [.mouthOpen: 0.6, .eyeOpen: -0.8, .eyeSmile: 0.25, .headY: -2.5, .earL: 0.3, .earR: 0.3, .whiskers: 0.3]),
            ClipKey(1.0, wide),
            ClipKey(1.6, wide),
            ClipKey(1.85, [.mouthOpen: 0, .eyeOpen: -0.5, .headY: -1]),
            ClipKey(1.95, [.tongue: 1, .eyeOpen: -0.4]),
            ClipKey(2.25, [.tongue: 0, .eyeOpen: -0.2]),
            ClipKey(2.35, [.headX: 0.8]),
            ClipKey(2.42, [.headX: -0.8]),
            ClipKey(2.5),
        ], loops: false)
    }
}
