import Foundation

public extension StateSpec {
    /// Awake: attending to the person, typing along, or resting.
    static let awake = StateSpec(id: .awake, parent: .cat)
}
