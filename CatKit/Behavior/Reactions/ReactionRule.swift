import Foundation

/// A one-off reaction: which gesture, if any, for this stimulus, and which for this tick. Listed in
/// the catalog, in the order the brain asks them; both default to none. A rule only reads the facts;
/// anything it needs remembered is kept by a projection.
public protocol ReactionRule: Sendable {
    /// Every gesture the rule can play, so the catalog can check their clips.
    var gestures: [Gesture] { get }
    /// Sees the facts as they were before the stimulus. Its gesture plays on the next tick, in arrival order.
    func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture?
    /// Runs each tick after the mode, its activities and "in the zone"; its gesture plays last.
    func tick(_ facts: BrainFacts, at t: TimeInterval) -> Gesture?
}

public extension ReactionRule {
    func react(to stimulus: any Stimulus, _ facts: BrainFacts, at t: TimeInterval) -> Gesture? { nil }
    func tick(_ facts: BrainFacts, at t: TimeInterval) -> Gesture? { nil }
}
