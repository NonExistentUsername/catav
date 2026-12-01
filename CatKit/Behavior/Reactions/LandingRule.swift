import Foundation

/// Lands on its feet when put down (only after a real drag).
public struct LandingRule: ReactionRule {
    public init() {}
    public var gestures: [Gesture] { [.landing] }

    public func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? {
        stimulus is DragEnded && facts.dragged ? .landing : nil
    }
}
