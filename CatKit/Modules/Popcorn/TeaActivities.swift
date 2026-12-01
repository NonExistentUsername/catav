import CoreGraphics
import Foundation

public extension Activity {
    /// A sip of tea: the left paw takes the mug ("grab"), lifts it to the mouth, a sip with eyes closed
    /// ("eat"), and sets it back down ("down"). The mug itself is drawn by `TeaMug`.
    static let sipTea = Activity(name: "sipTea", weight: 0, sleepyWeight: 0, wakes: false,
                                 clip: ClipSpec("sipTea") { a in
        let reach: [PoseChannel: CGFloat] = [.pawLWeight: 1, .headX: -1.2, .gazeX: -0.6, .gazeY: 0.4]
        let lifted: [PoseChannel: CGFloat] = [.pawLWeight: 1, .headX: -0.5, .headY: 1.6, .headTilt: -0.04]
        let sip: [PoseChannel: CGFloat] = [.pawLWeight: 1, .headX: -0.6, .headY: 2.4, .headTilt: -0.05, .eyeOpen: -0.9,
                                           .mouthOpen: 0.15]
        // The paw settles at the grip before taking the mug and after setting it down (its spring has
        // caught up by then), so the mug never jumps between the desk and the paw.
        return Clip(duration: 2.1, keys: [
            ClipKey(0),
            ClipKey(0.32, reach, pawL: a.pawL(53, 98)),
            ClipKey(0.6, reach, pawL: a.pawL(53, 98)),
            // The held mug sits 8 left of and 8 above the paw, so these put its rim at the mouth.
            ClipKey(1.0, lifted, pawL: a.mouth(98, 88)),
            ClipKey(1.15, sip, pawL: a.mouth(101, 85)),
            ClipKey(1.35, sip.merging([.mouthOpen: 0, .eyeSmile: 0.3]) { $1 }, pawL: a.mouth(101, 85)),
            ClipKey(1.62, reach, pawL: a.pawL(53, 98)),
            ClipKey(1.9, reach.merging([.eyeSmile: 0.3]) { $1 }, pawL: a.pawL(53, 98)),
            ClipKey(2.1),
        ], markers: [ClipMarker(name: "grab", at: 0.58), ClipMarker(name: "eat", at: 1.15), ClipMarker(name: "down", at: 1.88)])
    })

    /// The mug dips behind the keyboard and comes back full (the same quick peek as popcorn's refill).
    static let refillTea = Activity(name: "refillTea", weight: 0, sleepyWeight: 0, wakes: false,
                                    clip: refillClip("refillTea"))
}
