import Foundation

/// New Year's Eve as the brain knows it: the burst that went off this tick, if any, and the
/// sparkler (held until, and the evening it was held).
public struct NewYearFact: Fact, Equatable {
    public var burstNow: Burst?
    public var sparklerUntil: TimeInterval = -.infinity
    public var sparklerEvening: UInt64?
    public static let initial = NewYearFact()
}

/// Follows the evening's fireworks schedule so the cat can glance up at each burst; calls a
/// sleeping cat up for midnight (−30 s … +60 s); notes the sparkler.
public struct NewYearProjection: Projection {
    public mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let s = stimulus as? ActivityStarted, s.activity == .holdSparkler else { return }
        facts[NewYearFact.self].sparklerUntil = t + s.activity.duration
        facts[NewYearFact.self].sparklerEvening = NewYearClock.evening(facts, at: t)?.seed
    }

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
        let midnight = last.map { MidnightNear.window.contains($0) } ?? false
        if midnight != facts.wakeCalls.contains(.newYear) {
            if midnight { facts.wakeCalls.insert(.newYear) } else { facts.wakeCalls.remove(.newYear) }
        }
    }
}
