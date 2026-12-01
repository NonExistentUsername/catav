import Foundation

public extension StateSpec {
    /// Nothing going on: the cat lives its own little life.
    static let resting = StateSpec(
        id: .resting, parent: .awake,
        idleActions: SpontaneousIdleActions(alwaysSleepy: false),
        gaze: FollowPointer())
}
