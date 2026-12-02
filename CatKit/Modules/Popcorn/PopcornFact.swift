import Foundation

/// What the cat snacks on during a viewing session.
public enum Snack: Sendable, Equatable {
    case popcorn, tea
}

/// A viewing session and the popcorn bucket's (or tea mug's) state. A session starts with the first video and
/// survives gaps (autoplay, ads, next-episode countdowns) of up to `Popcorn.gapAllowed`.
public struct Popcorn: Fact, Equatable {
    public static let capacity = 15
    /// How long the screen may go without video before the session ends.
    public static let gapAllowed: TimeInterval = 20
    /// The watching mood (and the bucket) start this long into a session, so short clips don't count.
    public static let settleDelay: TimeInterval = 3
    /// The first bite comes this long into a session.
    public static let firstBiteAfter: TimeInterval = 30

    public var sessionSince: TimeInterval?
    public var videoOn = false
    public var piecesLeft = Popcorn.capacity
    /// Bites this session (the pace slows as it grows).
    public var bites = 0
    /// Random choices made so far: the next one's draw number (kept across sessions).
    public var draws: UInt64 = 0
    public var nextSnackAt: TimeInterval = .infinity
    /// Chosen when the session starts and kept until it ends.
    public var snack: Snack = .popcorn

    public static let initial = Popcorn()

    /// The session has lasted long enough to settle in and watch.
    public func settled(at t: TimeInterval) -> Bool {
        guard let since = sessionSince else { return false }
        return t - since >= Self.settleDelay
    }

    public var fill: Double { Double(piecesLeft) / Double(Self.capacity) }
}

/// Keeps the `Popcorn` fact: starts a session on the first video, ends it after a long gap, and at
/// once for a clip shorter than the settle delay. It keeps running while popcorn is switched off
/// (the switch takes the mood and the bucket away), so switching back on resumes the session.
public struct PopcornProjection: Projection {
    /// When the current gap ends the session; kept here so idle ticks don't read the fact.
    private var sessionEndsAt: TimeInterval?

    public init() {}

    public mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        if let s = stimulus as? ActivityStarted {
            snack(s.activity, &facts, at: t)
            return
        }
        guard let s = stimulus as? VideoPlayingChanged else { return }
        var p = facts[Popcorn.self]
        if s.on {
            if p.sessionSince == nil {
                p = Popcorn(draws: p.draws)
                p.sessionSince = t
                p.nextSnackAt = t + Popcorn.firstBiteAfter
                let choice = facts.config.modules[PopcornModule.snack]
                p.snack = choice == 2 || (choice == 0 && facts[CalendarDay.self].isWinter) ? .tea : .popcorn
            }
            p.videoOn = true
            sessionEndsAt = nil
        } else if p.videoOn {
            if !p.settled(at: t) {   // a short clip: no session at all
                p = Popcorn(draws: p.draws)
                sessionEndsAt = nil
            } else {
                p.videoOn = false
                sessionEndsAt = t + Popcorn.gapAllowed
            }
        }
        facts[Popcorn.self] = p
    }

    /// Counts the cat's own bites and schedules the next one.
    private func snack(_ activity: Activity, _ facts: inout BrainFacts, at t: TimeInterval) {
        var p = facts[Popcorn.self]
        guard p.sessionSince != nil else { return }
        switch activity {
        case .eatPopcorn, .sipTea:
            p.piecesLeft -= 1
            p.bites += 1
            if p.piecesLeft == 0 {
                p.nextSnackAt = t + activity.duration + 2
            } else {
                let jitter = facts.random(.popcorn, draw: p.draws, in: 0...1)
                p.draws += 1
                p.nextSnackAt = t + activity.duration + Self.interval(afterBites: p.bites, jitter: jitter)
            }
        case .refillPopcorn, .refillTea:
            p.piecesLeft = Popcorn.capacity
            p.nextSnackAt = t + activity.duration + 2
        default: return
        }
        facts[Popcorn.self] = p
    }

    /// Seconds between bites: 8 s growing by 1.2 s a bite up to 25 s, ±15 %.
    static func interval(afterBites bites: Int, jitter: Double) -> TimeInterval {
        min(25, 8 + 1.2 * Double(bites)) * (0.85 + 0.3 * jitter)
    }

    public mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        guard let end = sessionEndsAt, t >= end else { return }
        sessionEndsAt = nil
        facts[Popcorn.self] = Popcorn(draws: facts[Popcorn.self].draws)
    }
}
