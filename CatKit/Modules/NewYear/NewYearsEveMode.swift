import CoreGraphics
import Foundation

public extension Mode {
    static let newYearsEve = Mode("newYearsEve")
}

/// The last half minute of the year and the first minute of the next, while the fireworks evening
/// applies (New Year and Fireworks on).
public struct MidnightNear: Condition {
    public static let window: Range<Double> = -30..<60
    public init() {}
    public func holds(_ facts: BrainFacts, at t: TimeInterval) -> Bool {
        NewYearClock.secondsFromMidnight(facts, at: t).map { Self.window.contains($0) } ?? false
    }
}

public extension ModeSpec {
    /// Counting down with the person: awake (a sleeping cat is called up, never against Nap Now),
    /// eyes bright, looking out; at midnight it holds up a sparkler. Typing outranks it, so the
    /// fireworks and countdown play while the cat's own moments wait.
    static let newYearsEve = ModeSpec(
        id: .newYearsEve, parent: .awake,
        traits: [
            UsesPose(NewYearsEvePose()),
            UsesGaze(LookAtUser()),
            UsesActivities(MidnightActivities()),
            StatusText(String(localized: "Counting down to the New Year")),
            FrameRatePreference.calm,
        ],
        entries: [Entry(when: MidnightNear(), rank: .rest.above(.asleep, .watchingVideo, .routine))])
}

/// Bright eyes, round pupils, ears forward, a hint of a smile.
public struct NewYearsEvePose: PoseStrategy {
    public init() {}
    public func basePose(_ ctx: PoseContext) -> (pose: Pose, paws: [Paw: CGPoint]) {
        var (b, paws) = NeutralPose().basePose(ctx)
        b.eyeOpen = 1.12; b.pupil = 0.75; b.earL = -0.15; b.earR = -0.15; b.eyeSmile = 0.15
        return (b, paws)
    }
}

/// At midnight (within the first 50 s of the year), the sparkler, once per evening.
public struct MidnightActivities: ActivityStrategy {
    public init() {}
    public var cancelsCurrentActivity: Bool { false }
    public func tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: BrainFacts, at t: TimeInterval) -> Activity? {
        guard let e = NewYearClock.evening(facts, at: t), e.seconds >= 0, e.seconds < 50,
              facts[NewYearFact.self].sparklerEvening != e.seed, t >= clock.activityUntil else { return nil }
        clock.activityUntil = t + Activity.holdSparkler.duration
        clock.nextActivityAt = clock.activityUntil + 4
        return .holdSparkler
    }
}
