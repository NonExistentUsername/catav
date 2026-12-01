import CoreGraphics
import Foundation

public extension Activity {
    /// A piece of popcorn: paw into the bucket, up to the mouth, a few chews. Only while watching.
    static let eatPopcorn = Activity(name: "eatPopcorn", duration: 1.6, weight: 0, sleepyWeight: 0, wakes: false,
                                     clip: .eatPopcorn)
    /// A quick peek into the empty bucket while it goes down for a refill and comes back full.
    static let refillPopcorn = Activity(name: "refillPopcorn", duration: 1.0, weight: 0, sleepyWeight: 0, wakes: false,
                                        clip: .refillPopcorn)
}

public extension ClipID {
    static let eatPopcorn = ClipID("eatPopcorn")
    static let refillPopcorn = ClipID("refillPopcorn")
}

public extension ClipSpec {
    /// Paw into the bucket, a piece up to the mouth, chews. The kernel in the paw is drawn by the
    /// bucket (between the clip's "grab" and "eat" markers; see `PopcornMotionLayer`).
    static let eatPopcorn = ClipSpec(.eatPopcorn) { a in
        let id = ClipID.eatPopcorn
        let look: [PoseChannel: CGFloat] = [.pawLWeight: 1, .headX: -1.6, .headTilt: -0.05, .gazeX: -0.7, .gazeY: 0.45]
        let lift: [PoseChannel: CGFloat] = [.pawLWeight: 1, .headY: 1.5, .eyeOpen: -0.15]
        return Clip(id: id, duration: 1.6, keys: [
            ClipKey(0),
            ClipKey(0.32, look, pawL: a.pawL(52, 80)),
            ClipKey(0.44, look.merging([.shoulderLift: 0.3]) { $1 }, pawL: a.pawL(50, 82.5)),
            ClipKey(0.8, lift, pawL: a.mouth(95, 82)),
            ClipKey(0.92, lift.merging([.mouthOpen: 0.55, .eyeOpen: -0.35]) { $1 }, pawL: a.mouth(97, 79)),
            ClipKey(1.04, [.pawLWeight: 0.6, .mouthOpen: 0, .headY: 1, .eyeOpen: -0.3, .whiskers: 0.15]),
            ClipKey(1.16, [.pawLWeight: 0.2, .mouthOpen: 0.25, .headY: 0.5, .eyeSmile: 0.3, .whiskers: 0.2]),
            ClipKey(1.28, [.mouthOpen: 0, .eyeSmile: 0.35, .whiskers: 0.15]),
            ClipKey(1.4, [.mouthOpen: 0.2, .eyeSmile: 0.3]),
            ClipKey(1.6),
        ], loops: false, markers: [ClipMarker(name: "grab", at: 0.44), ClipMarker(name: "eat", at: 0.92)])
    }

    /// A quick peek down into the bucket as it drops for a refill and pops back up full.
    static let refillPopcorn = ClipSpec(.refillPopcorn) { a in
        let id = ClipID.refillPopcorn
        let peek: [PoseChannel: CGFloat] = [.headX: -2.2, .headY: 2.2, .headTilt: -0.08, .gazeX: -0.85, .gazeY: 0.8,
                                            .bodyLean: -0.25, .earL: -0.2, .earR: -0.2]
        return Clip(id: id, duration: 1.0, keys: [
            ClipKey(0),
            ClipKey(0.22, peek),
            ClipKey(0.6, peek),
            ClipKey(0.78, [.headY: -0.8, .eyeOpen: 0.12, .earL: -0.25, .earR: -0.25]),
            ClipKey(1.0),
        ], loops: false, markers: [ClipMarker(name: "bottom", at: 0.45)])
    }
}
