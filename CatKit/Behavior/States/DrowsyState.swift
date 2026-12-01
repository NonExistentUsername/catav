import Foundation

public extension StateSpec {
    /// Getting sleepy after a while without input.
    static let drowsy = StateSpec(
        id: .drowsy, parent: .resting,
        idleActions: SpontaneousIdleActions(alwaysSleepy: true))
}
