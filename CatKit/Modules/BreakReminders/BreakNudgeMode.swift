import CoreGraphics
import Foundation

public extension ModeSpec {
    /// Stretching to suggest a break after a long typing session.
    static let breakNudge = ModeSpec(
        id: .breakNudge, parent: .attending,
        traits: [
            UsesPose(BreakNudgePose()),
            AnimationLifecycle(clearsActivityClipsOnEnter: true, clipOnEnter: .bigStretch),
            StatusText(String(localized: "Time for a stretch")),
        ],
        entries: [Entry(when: BreakDue(), priority: .wellbeing)])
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

public extension ClipID {
    static let bigStretch = ClipID("bigStretch")
}

public extension ClipSpec {
    /// A big stretch and a slow blink: time for a break.
    static let bigStretch = ClipSpec("bigStretch") { a in
        return Clip.stretchClip(duration: 2.6, thenSlowBlink: true, a)
    }
}
