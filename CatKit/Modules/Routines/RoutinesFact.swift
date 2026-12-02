import Foundation

/// The cat's own routines, each an activity with a cooldown and a weight.
public enum Routine: String, Sendable, CaseIterable {
    case eat, wash, litter, paperClip

    public var activity: Activity {
        switch self {
        case .eat: .eatMeal
        case .wash: .wash
        case .litter: .litterTrip
        case .paperClip: .batPaperClip
        }
    }

    /// At most this often.
    public var cooldown: TimeInterval {
        switch self {
        case .eat: 2 * 3600
        case .wash: 30 * 60
        case .litter: 3 * 3600
        case .paperClip: 6 * 3600
        }
    }

    var weight: Double {
        switch self {
        case .eat: 0.5
        case .wash: 0.7
        case .litter: 0.35
        case .paperClip: 0.3
        }
    }

    var toggle: SettingKey<Bool> {
        switch self {
        case .eat: RoutinesModule.eats
        case .wash: RoutinesModule.washes
        case .litter: RoutinesModule.litter
        case .paperClip: RoutinesModule.paperClip
        }
    }

    static func of(_ activity: Activity) -> Routine? { allCases.first { $0.activity == activity } }
}

/// The routine due, the one playing (picked or requested), when each last ran, and when the cat
/// picks again.
public struct Routines: Fact, Equatable {
    public var due: Routine?
    public var playing: Routine?
    public var playingSince: TimeInterval?
    public var playingUntil: TimeInterval?
    public var last: [Routine: TimeInterval] = [:]
    /// While awake and away: the earliest next pick.
    public var nextPickAt: TimeInterval?
    /// While asleep: when the cat may wake for a routine.
    public var napWakeAt: TimeInterval?
    /// Routines in this absence (naps grow likelier with each).
    public var done = 0
    /// Random choices made so far: the next one's draw number (kept across absences).
    public var draws: UInt64 = 0
    /// The last input time this absence began after; a newer one is the person back.
    public var absenceOf: TimeInterval?
    public static let initial = Routines()
}

/// Keeps `Routines`:
/// - From 90 s away (and not before the drowsy delay), the awake cat picks a nap (the sleep path as
///   ever; it may pick again in 2–4 minutes if still awake) or a routine whose cooldown is over.
///   After a routine it rests 30–90 s, then picks again, naps likelier each time.
/// - Asleep for 15–30 minutes (twice that at bedtime), it may wake (a wake call) for a routine, or
///   sleep on. Nap Now is never interrupted.
/// - Any input clears the pick at once (the person is back).
/// Repeatable: each random choice is the next draw from the cat's seed (`Routines.draws`), never the time. After a jump in time (the Mac
/// woke from sleep) nothing is picked on that tick: the cat just goes to sleep.
public struct RoutinesProjection: Projection {
    private var lastTick: TimeInterval?

    public init() {}

    public mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        guard let s = stimulus as? ActivityStarted, let r = Routine.of(s.activity) else { return }
        facts[Routines.self].playing = r
        facts[Routines.self].playingSince = t
        facts[Routines.self].playingUntil = t + s.activity.duration
        facts[Routines.self].last[r] = t
    }

    public mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        let before = facts[Routines.self]
        var r = before
        let jumped = lastTick.map { t - $0 > 5 } ?? false
        lastTick = t
        update(&r, facts, at: t, jumped: jumped)
        if r != before { facts[Routines.self] = r }
        let calling = r.due != nil
        if calling != facts.wakeCalls.contains(.routines) {
            if calling { facts.wakeCalls.insert(.routines) } else { facts.wakeCalls.remove(.routines) }
        }
    }

    private func update(_ r: inout Routines, _ facts: BrainFacts, at t: TimeInterval, jumped: Bool) {
        let modules = facts.config.modules
        let anyOn = Routine.allCases.contains { modules[$0.toggle] }
        guard modules.isOn(.routines, default: true), anyOn else {
            r.due = nil; r.playing = nil; r.playingSince = nil; r.playingUntil = nil; r.nextPickAt = nil; r.napWakeAt = nil
            return
        }
        // The person is back (or this is the first tick). The app's idle reports come from another
        // clock and nudge `lastInputAt` by milliseconds: only a move of over a second is a return.
        if r.absenceOf.map({ facts.lastInputAt > $0 + 1 }) ?? true {
            // A routine they asked for (the request counts as input) keeps playing.
            let requested = r.playingSince.map { $0 >= facts.lastInputAt } ?? false
            var fresh = Routines(last: r.last, absenceOf: facts.lastInputAt)
            fresh.draws = r.draws
            if requested { fresh.playing = r.playing; fresh.playingSince = r.playingSince; fresh.playingUntil = r.playingUntil }
            r = fresh
        }
        if let until = r.playingUntil {
            if t >= until {
                r.playing = nil
                r.playingSince = nil
                r.playingUntil = nil
                r.due = nil
                r.done += 1
                r.nextPickAt = t + random(&r, facts, 30...90)
            }
            return
        }
        guard r.due == nil else { return }   // waiting for the routine mood to start it

        if let asleep = facts.asleepSince {
            r.nextPickAt = nil
            guard facts.napAt == nil else { r.napWakeAt = nil; return }
            // Naps run 15–30 minutes, twice that at bedtime; then the cat may wake for a routine, or
            // sleep on (naps weigh more at bedtime and with "Rarely").
            let nap = 900.0...1800.0, length = facts.bedtime ? 2.0 : 1.0
            if jumped { r.napWakeAt = t + random(&r, facts, nap) * length; return }   // the display just woke: not now
            let wake = r.napWakeAt ?? asleep + random(&r, facts, nap) * length
            r.napWakeAt = wake
            guard t >= wake else { return }
            if let pick = pick(&r, facts, at: t, naps: true) { r.due = pick; r.napWakeAt = nil } else { r.napWakeAt = t + random(&r, facts, nap) * length }
            return
        }
        r.napWakeAt = nil
        if jumped { r.nextPickAt = t + random(&r, facts, 120...240); return }
        let drowsy = min(60, facts.config.sleepDelay / 2) * (facts.bedtime ? 0.5 : 1)
        guard t - facts.lastInputAt >= max(90, drowsy), t >= (r.nextPickAt ?? 0) else { return }
        if let pick = pick(&r, facts, at: t, naps: true, done: r.done) {
            r.due = pick
        } else {
            r.nextPickAt = t + random(&r, facts, 120...240)   // a nap: sleep comes as ever; look again if still awake
        }
    }

    /// A routine, or nil for a nap (or when nothing is pickable).
    private func pick(_ r: inout Routines, _ facts: BrainFacts, at t: TimeInterval, naps: Bool, done: Int = 0) -> Routine? {
        let modules = facts.config.modules
        let scale = [0.5, 1, 2][min(max(Int(modules[RoutinesModule.often]), 0), 2)]
        let last = facts[Routines.self].last
        let options = Routine.allCases.filter { modules[$0.toggle] && t - (last[$0] ?? -.infinity) >= $0.cooldown }
        let weights = options.map { $0.weight * scale }
        let nap = naps ? 1.2 * (facts.bedtime ? 6 : 1) * pow(1.5, Double(done)) : 0
        let total = weights.reduce(0, +) + nap
        guard total > 0, !options.isEmpty else { return nil }
        var x = random(&r, facts, 0...total)
        for (i, o) in options.enumerated() {
            x -= weights[i]
            if x < 0 { return o }
        }
        return nil
    }

    /// The next random choice: from the cat's seed and this module's draw counter, never the time.
    private func random(_ r: inout Routines, _ facts: BrainFacts, _ range: ClosedRange<Double>) -> Double {
        defer { r.draws += 1 }
        return facts.random(.routines, draw: r.draws, in: range)
    }
}
