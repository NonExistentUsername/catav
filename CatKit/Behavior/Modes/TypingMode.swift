import CoreGraphics
import Foundation

public extension ModeSpec {
    /// Typing along with the person, key for key.
    static let typing = ModeSpec(
        id: .typing, parent: .awake,
        traits: [
            UsesActivities(HoldOffActivities(cancelsCurrent: true)),
            UsesGaze(LookAtLastKey()),
            ShowsFocus(true),
            UsesPose(TypingPose()),
            AnimationLifecycle(clearsActivityClipsOnEnter: true),
            FrameRatePreference.active,
            StatusText(String(localized: "Typing with you")),
        ],
        entries: [Entry(when: KeyedRecently(), priority: .work)])
}

/// Attentive, ears slightly forward; in the zone: ears back, pupils narrow, eyes a little lidded.
public struct TypingPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.earL = -0.08; b.earR = -0.08; b.pupil = 0.4; b.headOffset.dy = 1
        if ctx.inZone { b.earL = -0.2; b.earR = -0.2; b.pupil = 0.18; b.whiskers = -0.1; b.lidTilt = -0.08; b.eyeOpen = 0.9 }
        return (b, paws)
    }
}
