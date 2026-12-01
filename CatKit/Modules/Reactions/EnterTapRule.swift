import Foundation

/// A nod at Return (or keypad Enter). Silent while Reactions is off (the brain skips an off module's rules).
public struct EnterTapRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.enterTap] }

    public func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        guard let key = stimulus as? KeyInput, key.kind == .down, !key.isRepeat,
              key.code == .return || key.code == .keypadEnter else { return nil }
        return .enterTap
    }
}
