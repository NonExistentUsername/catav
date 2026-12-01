import Foundation

/// A stroke over the cat lingers.
public struct StrokeLingers: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool { t < f.pettingUntil }
}
