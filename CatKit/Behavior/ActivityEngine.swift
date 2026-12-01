import Foundation

/// Requested and spontaneous activities. A requested activity starts on the next tick (the mode may
/// redirect it); otherwise the mode's activity strategy may start one.
struct ActivityEngine: Sendable {
    private var picker: ActivityPicker
    private var forced: Activity?

    init(seed: UInt64, activities: [Activity]) { picker = ActivityPicker(seed: seed, activities: activities) }

    /// Activities the picker leaves out (their module is off). A requested one still plays.
    var excluded: Set<Activity> {
        get { picker.excluded }
        set { picker.excluded = newValue }
    }

    mutating func receive(_ stimulus: any Stimulus) {
        if let request = stimulus as? ActivityRequested { forced = request.activity }
    }

    /// Seconds until the next spontaneous activity (a draw from the picker's random stream).
    mutating func interval(bedtime: Bool) -> TimeInterval { picker.interval(bedtime: bedtime) }

    /// The activity that starts this tick, if any, and the mode a requested one redirects to.
    mutating func tick(_ lifecycle: any ModeLifecycle, _ strategy: any ActivityStrategy, _ facts: inout BrainFacts,
                       at t: TimeInterval) -> (redirected: Mode?, started: Activity?, requested: Bool) {
        if let f = forced {
            forced = nil
            let redirected = lifecycle.redirect(forced: f, &facts)
            facts.activity.activityUntil = t + f.duration
            facts.activity.nextActivityAt = facts.activity.activityUntil + picker.interval(bedtime: facts.bedtime)
            return (redirected, f, true)
        }
        var clock = facts.activity
        let started = strategy.tick(&clock, picker: &picker, facts: facts, at: t)
        facts.activity = clock
        return (nil, started, false)
    }
}
