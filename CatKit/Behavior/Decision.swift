import Foundation

/// Why a gesture was not played.
public enum HoldReason: String, Sendable {
    case typing, budget
}

/// One thing the brain decided, and why. Recorded only while tracing (`CatBrain.tracing`).
public enum Decision: Sendable, Equatable, CustomStringConvertible {
    /// The mode changed because this transition's condition held.
    case modeChanged(from: Mode, to: Mode, priority: Priority, condition: String)
    /// A requested activity woke the cat into this mode.
    case redirected(to: Mode, by: Activity)
    case activityStarted(Activity, requested: Bool)
    /// `by` is the reaction rule's type name, or "lifecycle" for a mode's entry/exit gesture.
    case gesturePlayed(Gesture, by: String)
    case gestureHeldBack(Gesture, by: String, reason: HoldReason)

    public var description: String {
        switch self {
        case let .modeChanged(from, to, priority, condition): "mode \(from) → \(to) (\(priority) \(condition))"
        case let .redirected(to, activity): "woke into \(to) for \(activity)"
        case let .activityStarted(activity, requested): "started \(activity)\(requested ? " (requested)" : "")"
        case let .gesturePlayed(gesture, by): "played \(gesture) (by \(by))"
        case let .gestureHeldBack(gesture, by, reason): "held back \(gesture) (by \(by)): \(reason.rawValue)"
        }
    }
}
