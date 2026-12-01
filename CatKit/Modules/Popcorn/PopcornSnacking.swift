import Foundation

/// While watching: decides when to snack (the projection counts bites and sets the pace). The
/// first bite is 30 s into the session; a quick refill follows soon after the bucket empties.
public struct PopcornSnacking: ActivityStrategy {
    public init() {}
    public var cancelsCurrentActivity: Bool { false }

    public func tick(_ clock: inout ActivityClock, picker: inout ActivityPicker, facts: BrainFacts,
                     at t: TimeInterval) -> Activity? {
        let p = facts[Popcorn.self]
        guard p.sessionSince != nil, t >= p.nextSnackAt, t >= clock.activityUntil else { return nil }
        let a: Activity = p.piecesLeft == 0 ? .refillPopcorn : .eatPopcorn
        clock.activityUntil = t + a.duration
        clock.nextActivityAt = clock.activityUntil + 8
        return a
    }
}
