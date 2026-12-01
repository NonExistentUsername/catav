import Foundation

public extension StateSpec {
    /// Sitting with the person, watching the pointer, with occasional idle actions.
    static let idle = StateSpec(
        id: .idle, parent: .resting,
        statusText: String(localized: "Keeping you company"))
}
