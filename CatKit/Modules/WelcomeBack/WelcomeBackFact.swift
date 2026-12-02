import Foundation

/// The Mac woke from sleep after `duration` seconds (wall clock). The brain's clock stops while the
/// Mac sleeps, so the app says how long it was.
public struct MacSlept: Stimulus, Equatable {
    public var duration: TimeInterval
    public init(duration: TimeInterval) { self.duration = duration }
}

/// When the person last came back after the chosen absence, and whether that's been greeted.
public struct WelcomeBack: Fact, Equatable {
    /// The last input time seen (nil before the first).
    public var seenInputAt: TimeInterval?
    /// Time the Mac slept since that input (the brain's clock stops while it sleeps).
    public var slept: TimeInterval = 0
    /// The input that ended the last long absence.
    public var returnedAt: TimeInterval?
    /// A return noticed as its input arrived, for the next tick.
    public var pending = false
    /// True for exactly the tick after a return is noticed.
    public var returnedNow = false
    /// The return already greeted (by the wake from sleep, or the rule).
    public var greetedAt: TimeInterval?
    public static let initial = WelcomeBack()

    /// A return to greet as a sleeping cat wakes: one at or after it fell asleep, not yet greeted.
    func greetsOnWaking(asleepSince: TimeInterval) -> TimeInterval? {
        guard let r = returnedAt, r >= asleepSince, greetedAt != r else { return nil }
        return r
    }
}

/// Notices a return as its input arrives (so it also works while the cat is hidden and not ticking):
/// the last input moved forward (by more than a second: the app's idle reports nudge it by
/// milliseconds) after at least the chosen absence, counting the time the Mac slept.
public struct WelcomeBackProjection: Projection {
    public init() {}

    public func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        var w = facts[WelcomeBack.self]
        if let s = stimulus as? MacSlept { w.slept += max(0, s.duration) }
        note(&w, facts)
        if w != facts[WelcomeBack.self] { facts[WelcomeBack.self] = w }
    }

    public func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        var w = facts[WelcomeBack.self]
        note(&w, facts)
        w.returnedNow = w.pending
        w.pending = false
        if w != facts[WelcomeBack.self] { facts[WelcomeBack.self] = w }
    }

    private func note(_ w: inout WelcomeBack, _ facts: BrainFacts) {
        let input = facts.lastInputAt
        guard let seen = w.seenInputAt else { w.seenInputAt = input; return }
        guard input > seen + 1 else { return }
        if facts.config.modules.isOn(.welcomeBack, default: true),
           input - seen + w.slept >= facts.config.modules[WelcomeBackModule.after] {
            w.returnedAt = input
            w.pending = true
        }
        w.seenInputAt = input
        w.slept = 0
    }
}

/// An awake cat greets a return at once; a sleeping one greets as it wakes (`AsleepLifecycle`), so
/// this stays quiet while it sleeps (Nap Now and a pointer don't wake it: the key that does will greet).
public struct WelcomeBackRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.welcomeBack] }
    public func tick(_ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        let w = facts[WelcomeBack.self]
        return w.returnedNow && w.greetedAt != w.returnedAt && facts.asleepSince == nil ? .welcomeBack : nil
    }
}
