import CoreGraphics
import Foundation

public extension ModeSpec {
    /// Being stroked: purring and kneading.
    static let petting = ModeSpec(
        id: .petting, parent: .attending,
        traits: [
            UsesActivities(PausedActivities()),
            Purrs(true),
            UsesPose(PettingPose()),
            Breathing(scale: 1.3),
            PurrTremble(true),
            Kneading(after: 2.5),
            AnimationLifecycle(clipsClearedOnExit: [.knead]),
            FrameRatePreference.active,
            StatusText(String(localized: "Purring")),
        ],
        entries: [Entry(when: StrokeLingers(), priority: .attention)])
}

/// Eyes squeezed into happy crescents, head tilted into the hand.
public struct PettingPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.eyeOpen = 0.3; b.eyeSmile = 0.8; b.earL = 0.12; b.earR = 0.12; b.pupil = 0.7; b.headTilt = 0.08
        return (b, paws)
    }
}

public extension ClipID {
    static let knead = ClipID("knead")
}

public extension ClipSpec {
    /// Paws knead alternately while being petted (loops).
    static let knead = ClipSpec("knead") { a in
        return Clip(duration: 0.9, keys: [
            ClipKey(0, [.pawLWeight: 1, .pawRWeight: 1], pawL: a.pawL(89, 113.5), pawR: a.pawR(111, 108.5)),
            ClipKey(0.45, [.pawLWeight: 1, .pawRWeight: 1], pawL: a.pawL(89, 108.5), pawR: a.pawR(111, 113.5)),
            ClipKey(0.9, [.pawLWeight: 1, .pawRWeight: 1], pawL: a.pawL(89, 113.5), pawR: a.pawR(111, 108.5)),
        ], loops: true)
    }
}
