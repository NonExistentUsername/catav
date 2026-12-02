import Foundation

/// When the person last came back after the chosen absence, and whether that's been greeted.
public struct WelcomeBack: Fact, Equatable {
    /// The last input time seen (nil before the first tick).
    public var seenInputAt: TimeInterval?
    /// The input that ended the last long absence.
    public var returnedAt: TimeInterval?
    /// True for exactly the tick a return is noticed.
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

/// Notices a return: the last input moved forward (by more than a second: the app's idle reports
/// nudge it by milliseconds) after at least the chosen absence. A Mac that slept counts as away.
public struct WelcomeBackProjection: Projection {
    public init() {}

    public func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        var w = facts[WelcomeBack.self]
        w.returnedNow = false
        let input = facts.lastInputAt
        if let seen = w.seenInputAt, input > seen + 1,
           facts.config.modules.isOn(.welcomeBack, default: true),
           input - seen >= facts.config.modules[WelcomeBackModule.after] {
            w.returnedAt = input
            w.returnedNow = true
        }
        w.seenInputAt = input
        if w != facts[WelcomeBack.self] { facts[WelcomeBack.self] = w }
    }
}

/// An awake cat greets a return at once (a sleeping one greets as it wakes: `AsleepLifecycle`).
public struct WelcomeBackRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.welcomeBack] }
    public func tick(_ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        let w = facts[WelcomeBack.self]
        return w.returnedNow && w.greetedAt != w.returnedAt ? .welcomeBack : nil
    }
}
