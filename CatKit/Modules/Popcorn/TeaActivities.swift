import CoreGraphics
import Foundation

public extension Activity {
    /// A sip of tea: the left paw takes the mug ("grab"), lifts it to the mouth, a sip with eyes closed
    /// ("eat"), and sets it back down ("down"). The mug itself is drawn by `TeaMug`.
    static let sipTea = Activity(name: "sipTea", weight: 0, sleepyWeight: 0, wakes: false,
                                 clip: ClipSpec("sipTea") { a in
        let reach: [PoseChannel: CGFloat] = [.pawLWeight: 1, .headX: -1.2, .gazeX: -0.6, .gazeY: 0.4]
        let lifted: [PoseChannel: CGFloat] = [.pawLWeight: 1, .headX: -1.4, .headY: 1.6, .headTilt: -0.06]
        let sip: [PoseChannel: CGFloat] = [.pawLWeight: 1, .headX: -1.8, .headY: 2.2, .headTilt: -0.08, .eyeOpen: -0.9,
                                           .mouthOpen: 0.15]
        return Clip(duration: 1.8, keys: [
            ClipKey(0),
            ClipKey(0.35, reach, pawL: a.pawL(53, 98)),
            ClipKey(0.4, reach, pawL: a.pawL(53, 98)),
            ClipKey(0.8, lifted, pawL: a.mouth(90, 86)),
            ClipKey(0.95, sip, pawL: a.mouth(91, 85)),
            ClipKey(1.15, sip.merging([.mouthOpen: 0, .eyeSmile: 0.3]) { $1 }, pawL: a.mouth(91, 85)),
            ClipKey(1.45, reach, pawL: a.pawL(53, 98)),
            ClipKey(1.6, [.pawLWeight: 0.5, .eyeSmile: 0.35]),
            ClipKey(1.8),
        ], markers: [ClipMarker(name: "grab", at: 0.4), ClipMarker(name: "eat", at: 0.95), ClipMarker(name: "down", at: 1.45)])
    })

    /// The mug dips behind the keyboard and comes back full (the same quick peek as popcorn's refill).
    static let refillTea = Activity(name: "refillTea", weight: 0, sleepyWeight: 0, wakes: false,
                                    clip: refillClip("refillTea"))
}
