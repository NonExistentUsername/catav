import Foundation

/// Asleep is due: Nap Now is in force, or no input for the sleep delay (halved at bedtime).
/// (An expired nap request is cleared by `RequestsProjection.tick`.)
public struct SleepDue: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        f.napAt != nil || t - f.lastInputAt >= f.config.sleepDelay * (f.bedtime ? 0.5 : 1)
    }
}

/// A sleeping cat stays asleep: Nap Now is in force, or sleep is due and no module calls it up
/// (`BrainFacts.wakeCalls`).
public struct StaysAsleep: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        f.napAt != nil || (f.wakeCalls.isEmpty && SleepDue().holds(f, at: t))
    }
}

/// Nap Now is in force (an expired request is cleared by `RequestsProjection.tick`).
public struct NapInForce: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { f.napAt != nil }
}

/// No input for the drowsy delay: half the sleep delay, at most a minute (halved at bedtime).
public struct IdleBeyondDrowsyDelay: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        t - f.lastInputAt >= min(60, f.config.sleepDelay / 2) * (f.bedtime ? 0.5 : 1)
    }
}
