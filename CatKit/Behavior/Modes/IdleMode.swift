import Foundation

public extension ModeSpec {
    /// Sitting with the person, watching the pointer, with occasional activities.
    static let idle = ModeSpec(
        id: .idle, parent: .resting,
        traits: [StatusText(String(localized: "Keeping you company"))],
        entries: [Entry(when: Always(), priority: .fallback)])
}
