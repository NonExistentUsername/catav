import Foundation

public extension StateSpec {
    /// Being carried to a new spot.
    static let dragged = StateSpec(
        id: .dragged, parent: .cat,
        idleActions: HoldOffIdleActions(cancelsCurrent: true))
}
