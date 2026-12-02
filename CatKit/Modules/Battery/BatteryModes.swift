import CoreGraphics
import Foundation

public extension Mode {
    static let batteryLow = Mode("batteryLow")
    static let batteryFlat = Mode("batteryFlat")
}

public extension ModeSpec {
    /// Low battery, while the person isn't typing: ears droop, eyes half-lidded.
    static let batteryLow = ModeSpec(
        id: .batteryLow, parent: .resting,
        traits: [UsesPose(BatteryLowPose()), StatusText(String(localized: "Low on battery"))],
        entries: [Entry(when: When("BatteryLow") { f, _ in f[Battery.self].low },
                        rank: .ambient.below(.drowsy, .listening, .listeningWithHeadphones))])

    /// Nearly empty, while the person isn't typing: flat on the keyboard's edge.
    static let batteryFlat = ModeSpec(
        id: .batteryFlat, parent: .resting,
        traits: [UsesActivities(HoldOffActivities(cancelsCurrent: false)), UsesPose(BatteryFlatPose()),
                 StatusText(String(localized: "Nearly out of battery"))],
        entries: [Entry(when: When("BatteryNearlyEmpty") { f, _ in f[Battery.self].nearlyEmpty },
                        rank: .ambient.above(.drowsy, .listening, .listeningWithHeadphones, .batteryLow))])
}

/// Drooping: ears out and down, lids half closed, the head a little lower.
public struct BatteryLowPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.earL = 0.35; b.earR = 0.35; b.eyeOpen = 0.6; b.lidTilt = 0.12; b.headOffset.dy = 1.5
        return (b, paws)
    }
}

/// Flat out: the body sunk and squashed onto the keyboard's edge, the head down, lids low.
public struct BatteryFlatPose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.bodyLift = 6; b.bodySquash = 0.25; b.headOffset.dy = 8; b.eyeOpen = 0.45; b.earL = 0.4; b.earR = 0.4
        b.lidTilt = 0.15
        return (b, paws)
    }
}
