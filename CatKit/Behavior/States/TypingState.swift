import Foundation

public extension StateSpec {
    /// Typing along with the person, key for key.
    static let typing = StateSpec(
        id: .typing, parent: .awake,
        idleActions: HoldOffIdleActions(cancelsCurrent: true),
        gaze: LookAtLastKey(),
        showsFocus: true)
}
