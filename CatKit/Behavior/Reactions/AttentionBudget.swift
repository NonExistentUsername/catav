import Foundation

/// "Never needy", as code: ambient reactions spend from a small allowance that refills slowly.
/// At most `capacity` in a burst, then one every `refillEvery` seconds.
public struct AttentionBudget: Sendable, Equatable {
    public static let capacity = 3.0
    public static let refillEvery: TimeInterval = 20

    public private(set) var tokens = AttentionBudget.capacity
    private var lastRefill: TimeInterval = -.infinity

    public init() {}

    /// Spends one token if there is one; refills for the time since the last call first.
    public mutating func spend(at t: TimeInterval) -> Bool {
        tokens = min(Self.capacity, tokens + (t - lastRefill) / Self.refillEvery)
        lastRefill = t
        guard tokens >= 1 else { return false }
        tokens -= 1
        return true
    }
}
