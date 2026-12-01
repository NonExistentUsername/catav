import CoreGraphics
import Foundation

public extension ModeSpec {
    /// Paws over its eyes while the person types into a password field.
    static let coveringEyes = ModeSpec(
        id: .coveringEyes, parent: .attending,
        traits: [
            UsesActivities(HoldOffActivities(cancelsCurrent: true)),
            UsesGaze(LookNowhere()),
            UsesPose(CoveringEyesPose()),
            Blinking(false),
            AnimationLifecycle(clearsActivityClipsOnEnter: true),
            FrameRatePreference.active,
            StatusText(String(localized: "Not looking")),
        ],
        entries: [Entry(when: SecureInputWatched(), priority: .safety)])
}

/// Head ducked, ears back, both paws over the eyes, with a small shy fidget.
public struct CoveringEyesPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, _) = NeutralPose().basePose(ctx)
        b.eyeOpen = 0; b.headOffset.dy = 5; b.shoulderLift = -8; b.coverEyes = 1; b.earL = 0.38; b.earR = 0.38
        b.whiskers = 0.2; b.pawScale = 1.25
        b.headTilt = 0.03 * CGFloat(sin(2 * .pi * ctx.now / 5))
        let l = ctx.layout
        return (b, [.left: l.eyeL + CGPoint(x: 1, y: 5), .right: l.eyeR + CGPoint(x: -1, y: 5)])
    }
}
