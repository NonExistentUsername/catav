import Foundation

/// SplitMix64: tiny, fast, deterministic for a given seed.
public struct SplitMix64: RandomNumberGenerator, Sendable {
    private var state: UInt64
    public init(seed: UInt64) { state = seed }
    public mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }
}

/// Picks what an idle cat does next: weighted, never the same thing twice in a row.
public struct ActivityPicker: Sendable {
    private var rng: SplitMix64
    private var last: Activity?
    /// Candidates in a fixed order (the order affects which one a given random draw picks).
    private let activities: [Activity]
    /// Never picked (their module is off); usually none.
    var excluded: Set<Activity> = []

    public init(seed: UInt64, activities: [Activity] = BehaviorCatalog.standard.activities) {
        rng = SplitMix64(seed: seed)
        self.activities = activities
    }

    private func weight(_ a: Activity, sleepy: Bool) -> Double { sleepy ? a.sleepyWeight : a.weight }

    /// `sleepy` is true when drowsy or at bedtime (more yawns). Nil when nothing can be picked (Idle
    /// life is off); then no random draw is made.
    public mutating func next(sleepy: Bool) -> Activity? {
        let pickable = activities.filter { weight($0, sleepy: sleepy) > 0 && !excluded.contains($0) }
        var candidates = pickable.filter { $0 != last }
        // Only one thing to do: doing it again beats doing nothing.
        if candidates.isEmpty { candidates = pickable }
        guard !candidates.isEmpty else { return nil }
        let total = candidates.reduce(0) { $0 + weight($1, sleepy: sleepy) }
        var pick = Double.random(in: 0..<total, using: &rng)
        for a in candidates {
            pick -= weight(a, sleepy: sleepy)
            if pick < 0 { last = a; return a }
        }
        last = candidates.last
        return last
    }

    /// Seconds until the next activity: 8–25 s, halved at bedtime.
    public mutating func interval(bedtime: Bool) -> TimeInterval {
        let base = Double.random(in: 8...25, using: &rng)
        return bedtime ? base / 2 : base
    }

    public mutating func unit() -> Double { Double.random(in: 0..<1, using: &rng) }
}
