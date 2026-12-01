import CoreGraphics
import Foundation

public extension Activity {
    /// Licks a paw and washes over one ear.
    static let groom = Activity(name: "groom", duration: 4.6, weight: 2, sleepyWeight: 2, clip: .groom)
}

public extension ClipID {
    static let groom = ClipID("groom")
}

public extension ClipSpec {
    /// Licks a paw and washes over one ear.
    static let groom = ClipSpec(.groom) { a in
        let id = ClipID.groom
        let mouthPaw = a.mouth(104, 85), lick = a.mouth(104, 83.5)
        let lap: [PoseChannel: CGFloat] = [.pawRWeight: 1, .headTilt: 0.14, .headY: 4, .eyeOpen: -0.9, .tongue: 1]
        let rest: [PoseChannel: CGFloat] = [.pawRWeight: 1, .headTilt: 0.1, .headY: 2.5, .eyeOpen: -0.9]
        let wash: [PoseChannel: CGFloat] = [.pawRWeight: 1, .headTilt: 0.26, .headY: 5, .earR: 0.45, .eyeOpen: -0.9]
        return Clip(id: id, duration: 4.6, keys: [
            ClipKey(0),
            ClipKey(0.2, [.headY: -1]),
            ClipKey(0.65, [.pawRWeight: 1, .headTilt: 0.12, .headY: 3, .eyeOpen: -0.85], pawR: mouthPaw),
            ClipKey(0.95, lap, pawR: lick), ClipKey(1.2, rest, pawR: mouthPaw),
            ClipKey(1.5, lap, pawR: lick), ClipKey(1.75, rest, pawR: mouthPaw),
            ClipKey(2.05, lap, pawR: lick), ClipKey(2.35, rest, pawR: mouthPaw),
            ClipKey(2.75, wash, pawR: a.mouth(113, 79)),
            ClipKey(3.05, wash, pawR: a.mouth(119, 70)),
            ClipKey(3.35, wash, pawR: a.mouth(121, 63)),
            ClipKey(3.75, [.pawRWeight: 1, .headTilt: 0.1, .headY: 2, .eyeOpen: -0.5], pawR: a.mouth(112, 86)),
            ClipKey(4.6),
        ], loops: false)
    }
}
