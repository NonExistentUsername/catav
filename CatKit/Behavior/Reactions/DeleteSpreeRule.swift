import Foundation

/// Ears flat once per delete spree, when reactions are on.
public struct DeleteSpreeRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.earsFlat] }

    public func tick(_ facts: inout BrainFacts, at t: TimeInterval) -> Gesture? {
        facts.config.reactionsEnabled && facts.metrics.deleteSpree(at: t) ? .earsFlat : nil
    }
}
