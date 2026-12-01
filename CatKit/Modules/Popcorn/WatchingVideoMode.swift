import CoreGraphics
import Foundation

public extension Mode {
    static let watchingVideo = Mode("watchingVideo")
}

public extension ModeSpec {
    /// Watching a video with the person, snacking on popcorn. Above sleep, so the cat stays awake;
    /// below typing, petting and being carried.
    static let watchingVideo = ModeSpec(
        id: .watchingVideo, parent: .awake,
        traits: [
            UsesPose(WatchingVideoPose()),
            UsesGaze(LookAtUser()),
            UsesActivities(PopcornSnacking()),
            FrameRatePreference.calm,
            StatusText(String(localized: "Watching with you")),
        ],
        entries: [.watchingVideo])
}

/// A calm, attentive sit: ears a little forward, pupils wide in the screen's glow.
public struct WatchingVideoPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.pupil = 0.62
        b.earL = -0.08; b.earR = -0.08
        b.headOffset.dy += 1
        return (b, paws)
    }
}
