import Foundation

/// While watching: the first bite 30 s into the session, then bites at a pace that slows from
/// about every 8 s to every 25 s; a quick refill soon after the bucket empties.
public struct PopcornSnacking: ActivityStrategy {
    public init() {}
    public var cancelsCurrentActivity: Bool { false }

    public func tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: inout BrainFacts,
                     at t: TimeInterval) -> Activity? {
        var p = facts[Popcorn.self]
        guard p.sessionSince != nil, t >= clock.activityUntil, t >= p.nextSnackAt else { return nil }
        let a: Activity
        if p.piecesLeft == 0 {
            a = .refillPopcorn
            p.piecesLeft = Popcorn.capacity
            clock.activityUntil = t + a.duration
            p.nextSnackAt = clock.activityUntil + 2
        } else {
            a = .eatPopcorn
            p.piecesLeft -= 1
            p.bites += 1
            clock.activityUntil = t + a.duration
            let pause = p.piecesLeft == 0 ? 2 : Self.interval(afterBites: p.bites, jitter: picker.unit())
            p.nextSnackAt = clock.activityUntil + pause
        }
        clock.nextActivityAt = p.nextSnackAt
        facts[Popcorn.self] = p
        return a
    }

    /// Seconds between bites: 8 s growing by 1.2 s a bite up to 25 s, ±15 %.
    static func interval(afterBites bites: Int, jitter: Double) -> TimeInterval {
        min(25, 8 + 1.2 * Double(bites)) * (0.85 + 0.3 * jitter)
    }
}
