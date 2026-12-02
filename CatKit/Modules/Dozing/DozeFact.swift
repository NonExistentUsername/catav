import Foundation

/// The typing stretch and the doze cycle: dozing until, then alert until.
public struct Doze: Fact, Equatable {
    public var stretchStart: TimeInterval?
    public var lastKey: TimeInterval = -.infinity
    public var dozingUntil: TimeInterval?
    public var alertUntil: TimeInterval = -.infinity
    /// Dozes so far in this stretch (varies each one's length).
    public var dozes = 0
    /// Random choices made so far: the next one's draw number (kept across stretches).
    public var draws: UInt64 = 0
    public static let initial = Doze()

    /// Ends a doze, however it ends (the cycle, a pause, a password field, Nap Now): the cat stays
    /// alert for 1–3 minutes. Nothing if it isn't dozing.
    public mutating func wake(at t: TimeInterval, seed: UInt64) {
        guard dozingUntil != nil else { return }
        dozingUntil = nil
        alertUntil = t + DozeProjection.random(&self, seed: seed, 60...180)
        dozes += 1
    }
}

/// Keeps `Doze`: a stretch runs while keys come less than 2 minutes apart. Once it's long enough
/// (half at bedtime) the cat dozes for 20–40 s, then stays alert 1–3 minutes, and so on. A doze
/// ends at once when the keys stop for 2 s (it's caught napping) or the feature is switched off.
public struct DozeProjection: Projection {
    public static let gap: TimeInterval = 120

    public init() {}

    public mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let k = stimulus as? KeyInput, k.kind == .down, !k.isRepeat else { return }
        var d = facts[Doze.self]
        if d.stretchStart == nil || t - d.lastKey >= Self.gap { d = Doze(stretchStart: t, draws: d.draws) }
        d.lastKey = t
        facts[Doze.self] = d
    }

    public mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        var d = facts[Doze.self]
        let before = d
        let on = facts.config.modules.isOn(.dozing, default: true)
        let after = facts.config.modules[DozingModule.after] * (facts.bedtime ? 0.5 : 1)
        if !on || d.stretchStart.map({ t - $0 < after }) ?? true || t - d.lastKey >= Self.gap {
            d.dozingUntil = nil
        } else if let until = d.dozingUntil {
            // The cycle's end, or the keys pausing (held keys count: their repeats keep `lastKeyAt` fresh).
            if t >= until || t - facts.lastKeyAt >= CatBrain.typingWindow { d.wake(at: t, seed: facts.seed) }
        } else if t >= d.alertUntil, t - facts.lastKeyAt < CatBrain.typingWindow {
            d.dozingUntil = t + Self.random(&d, seed: facts.seed, 20...40)
        }
        if d != before { facts[Doze.self] = d }
    }

    /// The next random choice: from the cat's seed and the doze's draw counter, never the time.
    static func random(_ d: inout Doze, seed: UInt64, _ range: ClosedRange<Double>) -> Double {
        defer { d.draws += 1 }
        return BrainFacts.random(seed: seed, .dozing, draw: d.draws, in: range)
    }
}
