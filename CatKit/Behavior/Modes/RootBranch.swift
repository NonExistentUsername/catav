import Foundation

public extension ModeSpec {
    /// The root: every default a state inherits unless it says otherwise.
    static let cat = ModeSpec(
        id: .cat,
        lifecycle: NoLifecycle(),
        activities: HoldOffActivities(cancelsCurrent: false),
        gaze: LookNowhere(),
        purrs: false,
        showsFocus: false,
        pose: NeutralPose(),
        life: LifeProfile(),
        animation: AnimationLifecycle(),
        frameRate: .calm,
        statusText: String(localized: "Keeping you company"))
}
