import Foundation

/// What the person asks of the cat: a nap, being carried, an activity. Drags and requested
/// activities count as input at the brain's current time; each tick, a nap ends once a key,
/// a keyboard event or a stroke follows it.
public struct RequestsProjection: Projection {
    public init() {}

    public func receive(_ stimulus: any Stimulus, _ facts: inout BrainFacts, at t: TimeInterval) {
        switch stimulus {
        case is NapRequested:
            // Sleep now and stay asleep until a key press or a stroke — mouse movement doesn't wake
            // a cat that was asked to nap (the click that asked would otherwise wake it at once).
            facts.napAt = max(t, facts.now)
            facts.activity.activityUntil = -.infinity
        case is DragBegan:
            facts.dragged = true
            facts.lastInputAt = max(facts.lastInputAt, facts.now)
        case is DragEnded:
            guard facts.dragged else { return }
            facts.dragged = false
            facts.lastInputAt = max(facts.lastInputAt, facts.now)
        case let request as ActivityRequested:
            if request.activity.wakes { facts.lastInputAt = max(facts.lastInputAt, facts.now) }
        default:
            break
        }
    }

    public func tick(_ facts: inout BrainFacts, at t: TimeInterval) {
        if let nap = facts.napAt, facts.lastKeyAt > nap || facts.lastStrokeAt > nap || facts.lastKeyboardAt > nap {
            facts.napAt = nil
        }
    }
}
