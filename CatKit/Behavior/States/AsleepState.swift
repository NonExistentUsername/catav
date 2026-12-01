import Foundation

public extension StateSpec {
    /// Curled up asleep, after a long idle or on request (Nap Now).
    static let asleep = StateSpec(id: .asleep, parent: .cat, lifecycle: AsleepLifecycle())
}

/// Falling asleep lets go of every key and ends the current action; waking shows a startle (if a
/// key woke it) or a gentle wake, and reschedules idle actions. A forced action other than the wave
/// wakes the cat to idle without a wake reaction.
public struct AsleepLifecycle: StateLifecycle {
    public init() {}

    public func didEnter(from previous: CatMood, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] {
        facts.asleepSince = t
        return [.cancelCurrentAction, .releaseAllHolds]
    }

    public func willExit(to next: CatMood, _ facts: inout BrainFacts, at t: TimeInterval) -> [BrainEffect] {
        let since = facts.asleepSince ?? t
        let woken: Reaction = facts.lastKeyAt > since || facts.lastKeyboardAt > since ? .startle : .gentleWake
        facts.asleepSince = nil
        return [.reactFirst(woken), .rescheduleIdleActions]
    }

    public func redirect(forced action: IdleAction, _ facts: inout BrainFacts) -> CatMood? {
        guard action != .wave else { return nil }
        facts.asleepSince = nil
        return .idle
    }
}
