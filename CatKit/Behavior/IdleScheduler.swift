import Foundation

public enum IdleAction: String, CaseIterable, Sendable {
    case lookAround, earTwitch, groom, stretch, yawn, tailCurl, sitShift, slowBlink
    /// Only ever played on request (onboarding hello), never chosen at random.
    case wave

    /// How long the action occupies the cat, in seconds.
    public var duration: TimeInterval {
        switch self {
        case .lookAround: 2.6
        case .earTwitch: 0.5
        case .groom: 4.2
        case .stretch: 2.8
        case .yawn: 2.3
        case .tailCurl: 2.2
        case .sitShift: 1.6
        case .slowBlink: 1.8
        case .wave: 2.2
        }
    }
}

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
public struct IdleScheduler: Sendable {
    private var rng: SplitMix64
    private var last: IdleAction?

    public init(seed: UInt64) { rng = SplitMix64(seed: seed) }

    private func weight(_ a: IdleAction, sleepy: Bool) -> Double {
        switch a {
        case .lookAround, .earTwitch: 3
        case .slowBlink, .groom, .tailCurl, .sitShift: 2
        case .stretch: 1
        case .yawn: sleepy ? 3 : 1
        case .wave: 0
        }
    }

    /// `sleepy` is true when drowsy or at bedtime (more yawns).
    public mutating func next(sleepy: Bool) -> IdleAction {
        let candidates = IdleAction.allCases.filter { $0 != last && weight($0, sleepy: sleepy) > 0 }
        let total = candidates.reduce(0) { $0 + weight($1, sleepy: sleepy) }
        var pick = Double.random(in: 0..<total, using: &rng)
        for a in candidates {
            pick -= weight(a, sleepy: sleepy)
            if pick < 0 { last = a; return a }
        }
        last = candidates.last
        return candidates.last ?? .lookAround
    }

    /// Seconds until the next idle action: 8–25 s, halved at bedtime.
    public mutating func interval(bedtime: Bool) -> TimeInterval {
        let base = Double.random(in: 8...25, using: &rng)
        return bedtime ? base / 2 : base
    }

    public mutating func unit() -> Double { Double.random(in: 0..<1, using: &rng) }
}
