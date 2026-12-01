import Foundation

public extension StateSpec {
    /// Paws over its eyes while the person types into a password field.
    static let coveringEyes = StateSpec(
        id: .coveringEyes, parent: .attending,
        idleActions: HoldOffIdleActions(cancelsCurrent: true),
        gaze: LookNowhere())
}
