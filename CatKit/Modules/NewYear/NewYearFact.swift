import Foundation

/// New Year's Eve as the brain knows it: the burst that went off this tick, if any.
public struct NewYearFact: Fact, Equatable {
    public var burstNow: Burst?
    public static let initial = NewYearFact()
}

/// Follows the evening's fireworks schedule so the cat can glance up at each burst.
public struct NewYearProjection: Projection {
    private var seed: UInt64?
    private var night: [Burst] = []
    private var next = 0
    private var last: Double?

    public init() {}

    public mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        var burst: Burst?
        if let e = NewYearClock.evening(facts, at: t) {
            if seed != e.seed { seed = e.seed; night = FireworksSchedule.night(seed: e.seed); last = nil }
            if let l = last, e.seconds >= l, e.seconds - l < 1 {
                while next < night.count, night[next].time <= e.seconds { burst = night[next]; next += 1 }
            } else {
                next = FireworksSchedule.firstAfter(e.seconds, in: night)
            }
            last = e.seconds
        } else {
            last = nil
        }
        if facts[NewYearFact.self].burstNow != burst { facts[NewYearFact.self].burstNow = burst }
    }
}
