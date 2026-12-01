import CoreGraphics
import Foundation

public extension StateSpec {
    /// Stretching to suggest a break after a long typing session.
    static let breakNudge = StateSpec(
        id: .breakNudge, parent: .attending,
        pose: BreakNudgePose(),
        animation: AnimationLifecycle(clearsIdleClipsOnEnter: true, clipOnEnter: .bigStretch),
        statusText: String(localized: "Time for a stretch"))
}

/// Wide-eyed and alert, looking at the person.
public struct BreakNudgePose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.eyeOpen = 1.12; b.pupil = 0.85; b.earL = -0.15; b.earR = -0.15
        return (b, paws)
    }
}
