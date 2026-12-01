import Foundation

public extension StateSpec {
    /// The root: every default a state inherits unless it says otherwise.
    static let cat = StateSpec(
        id: .cat,
        lifecycle: NoLifecycle(),
        idleActions: HoldOffIdleActions(cancelsCurrent: false),
        gaze: LookNowhere(),
        purrs: false,
        showsFocus: false,
        pose: NeutralPose(),
        life: LifeProfile(),
        animation: AnimationLifecycle(),
        frameRate: .calm,
        statusText: String(localized: "Keeping you company"))
}
