import CoreGraphics
import Foundation

public extension StateSpec {
    /// Being stroked: purring and kneading.
    static let petting = StateSpec(
        id: .petting, parent: .attending,
        idleActions: PausedIdleActions(),
        purrs: true,
        pose: PettingPose(),
        life: LifeProfile(breathScale: 1.3, purrTremble: true, kneadAfter: 2.5),
        animation: AnimationLifecycle(clipsClearedOnExit: [.knead]),
        frameRate: .active,
        statusText: String(localized: "Purring"))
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
