import Foundation

public extension ModeSpec {
    /// Nothing going on: the cat lives its own little life.
    static let resting = ModeSpec(
        id: .resting, parent: .awake,
        traits: [UsesActivities(SpontaneousActivities(alwaysSleepy: false)), UsesGaze(FollowPointer())])
}
