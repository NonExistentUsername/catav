import Foundation

public extension Mode {
    static let routine = Mode("routine")
}

/// A routine is due (or playing).
public struct RoutineDue: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { f[Routines.self].due != nil }
}

public extension ModeSpec {
    /// Busy with a routine of its own: plays it at once, and looks at what it's doing. Above sleep
    /// (a due routine has called a sleeping cat up) and below typing, petting, a video (`.rest + 20`)
    /// and midnight. However it's left (the routine's end, the pointer, a stroke, a key, Nap Now), the
    /// routine stops there and then: its clip, its props and a duck all end together.
    static let routine = ModeSpec(
        id: .routine, parent: .resting,
        traits: [
            UsesActivities(RoutineActivities()),
            UsesGaze(LookNowhere()),
            UsesLifecycle(RoutineLifecycle()),
            AnimationLifecycle(clipsClearedOnExit: Routine.allCases.map(\.activity.clip)),
            StatusText(String(localized: "Taking care of itself")),
        ],
        entries: [Entry(when: RoutineDue(), rank: .rest.above(.asleep).below(.watchingVideo))])
}

/// Leaving the routine mood ends the routine: nothing due or playing, the activity cancelled.
public struct RoutineLifecycle: ModeLifecycle {
    public init() {}
    public func willExit(to next: Mode, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] {
        facts[Routines.self].due = nil
        facts[Routines.self].playing = nil
        facts[Routines.self].playingSince = nil
        facts[Routines.self].playingUntil = nil
        return [.cancelCurrentActivity]
    }
}

/// Starts the due routine's activity as soon as the cat is free.
public struct RoutineActivities: ActivityStrategy {
    public init() {}
    public var cancelsCurrentActivity: Bool { false }
    public func tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: BrainFacts, at t: TimeInterval) -> Activity? {
        let r = facts[Routines.self]
        guard let due = r.due, r.playingUntil == nil, t >= clock.activityUntil else { return nil }
        let a = due.activity
        clock.activityUntil = t + a.duration
        clock.nextActivityAt = clock.activityUntil + 8
        return a
    }
}
