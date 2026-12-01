import Foundation

/// A viewing session and the popcorn bucket's state. A session starts with the first video and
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
    public var nextSnackAt: TimeInterval = .infinity

    public static let initial = Popcorn()

    /// The session has lasted long enough to settle in and watch.
    public func settled(at t: TimeInterval) -> Bool {
        guard let since = sessionSince else { return false }
        return t - since >= Self.settleDelay
    }

    public var fill: Double { Double(piecesLeft) / Double(Self.capacity) }
}

/// Keeps the `Popcorn` fact: starts a session on the first video, ends it after a long gap, at
/// once for a clip shorter than the settle delay, and at once when popcorn is switched off.
public struct PopcornProjection: Projection {
    /// When the current gap ends the session; kept here so idle ticks don't read the fact.
    private var sessionEndsAt: TimeInterval?

    public init() {}

    public mutating func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        if stimulus is PopcornSwitchedOff {
            facts[Popcorn.self] = .initial
            sessionEndsAt = nil
            return
        }
        guard let s = stimulus as? VideoPlayingChanged else { return }
        var p = facts[Popcorn.self]
        if s.on {
            if p.sessionSince == nil {
                p = .initial
                p.sessionSince = t
                p.nextSnackAt = t + Popcorn.firstBiteAfter
            }
            p.videoOn = true
            sessionEndsAt = nil
        } else if p.videoOn {
            if !p.settled(at: t) {   // a short clip: no session at all
                p = .initial
                sessionEndsAt = nil
            } else {
                p.videoOn = false
                sessionEndsAt = t + Popcorn.gapAllowed
            }
        }
        facts[Popcorn.self] = p
    }

    public mutating func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        guard let end = sessionEndsAt, t >= end else { return }
        sessionEndsAt = nil
        facts[Popcorn.self] = .initial
    }
}
