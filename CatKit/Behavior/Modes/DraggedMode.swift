import CoreGraphics
import Foundation

public extension ModeSpec {
    /// Being carried to a new spot.
    static let dragged = ModeSpec(
        id: .dragged, parent: .cat,
        traits: [
            UsesActivities(HoldOffActivities(cancelsCurrent: true)),
            UsesPose(DraggedPose()),
            AnticipatesGrab(false),
            AnimationLifecycle(clearsActivityClipsOnEnter: true),
            FrameRatePreference.active,
            StatusText(String(localized: "Being carried")),
        ],
        entries: [Entry(when: IsDragged(), priority: .physical)])
}

/// Held up: eyes wide, ears out, legs dangling, tail hanging.
public struct DraggedPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, _) = NeutralPose().basePose(ctx)
        b.eyeOpen = 1.2; b.pupil = 0.95; b.earL = 0.35; b.earR = 0.35; b.bodyLift = -3
        b.tailBase = 1.45; b.tailCurl = 0.3; b.whiskers = 0.2
        let l = ctx.layout
        return (b, [.left: l.shoulderL + CGPoint(x: -3, y: 24), .right: l.shoulderR + CGPoint(x: 3, y: 24)])
    }
}
