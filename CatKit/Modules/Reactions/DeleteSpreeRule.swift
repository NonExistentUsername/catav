import Foundation

/// Ears flat once per delete spree, when reactions are on (the keyboard projection notices the spree).
public struct DeleteSpreeRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.earsFlat] }

    public func tick(_ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        facts.deleteSpreeBegan ? .earsFlat : nil
    }
}
