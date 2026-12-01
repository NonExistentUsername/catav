import Foundation

public extension StateSpec {
    /// Stretching to suggest a break after a long typing session.
    static let breakNudge = StateSpec(id: .breakNudge, parent: .attending)
}
