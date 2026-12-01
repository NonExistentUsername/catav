import CoreGraphics
import Foundation

public extension StateSpec {
    /// Getting sleepy after a while without input.
    static let drowsy = StateSpec(
        id: .drowsy, parent: .resting,
        idleActions: SpontaneousIdleActions(alwaysSleepy: true),
        pose: DrowsyPose(),
        statusText: String(localized: "Getting sleepy"))
}

/// Heavy lids, head sinking, ears relaxed.
public struct DrowsyPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.eyeOpen = 0.55; b.lidTilt = 0.18; b.headOffset.dy = 2.5; b.earL = 0.15; b.earR = 0.15; b.pupil = 0.55
        return (b, paws)
    }
}
