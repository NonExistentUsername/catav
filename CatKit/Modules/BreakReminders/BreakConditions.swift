import Foundation

/// The break reminder is due or showing (its timers advance in `KeyboardProjection.tick`).
public struct BreakDue: Condition {
    public init() {}
    public func holds(_ f: BrainFacts, at t: TimeInterval) -> Bool {
        f.breaks.nudgeStart != nil
    }
}
