import Foundation

public extension StateSpec {
    /// Curled up asleep, after a long idle or on request (Nap Now).
    static let asleep = StateSpec(id: .asleep, parent: .cat)
}
