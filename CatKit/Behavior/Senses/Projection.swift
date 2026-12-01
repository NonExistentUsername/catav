import Foundation

/// Keeps some of `BrainFacts` current: `receive` reads stimuli, `tick` does time-only upkeep
/// before each tick's mode is chosen. One per sense, listed in the catalog; both default to nothing.
public protocol Projection: Sendable {
    /// Runs after the brain's own parts have seen the stimulus against the facts as they were.
    mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval)
    mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval)
}

public extension Projection {
    mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {}
    mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval) {}
}
