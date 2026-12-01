import Foundation

public extension StateSpec {
    /// Being stroked: purring and kneading.
    static let petting = StateSpec(
        id: .petting, parent: .attending,
        idleActions: PausedIdleActions(),
        purrs: true)
}
