import Foundation

// Brain and presentation traits. Animation traits live with the layer that reads them
// (`CatKit/Animation/Layers/`).

/// What happens on entering and leaving the mode.
public struct UsesLifecycle: Trait {
    public let strategy: any ModeLifecycle
    public init(_ strategy: some ModeLifecycle) { self.strategy = strategy }
    public static var standard: UsesLifecycle { UsesLifecycle(NoLifecycle()) }
}

/// When spontaneous activities may start.
public struct UsesActivities: Trait {
    public let strategy: any ActivityStrategy
    public init(_ strategy: some ActivityStrategy) { self.strategy = strategy }
    public static var standard: UsesActivities { UsesActivities(HoldOffActivities(cancelsCurrent: false)) }
}

/// Where the cat looks.
public struct UsesGaze: Trait {
    public let strategy: any GazeStrategy
    public init(_ strategy: some GazeStrategy) { self.strategy = strategy }
    public static var standard: UsesGaze { UsesGaze(LookNowhere()) }
}

/// The mode's resting pose.
public struct UsesPose: Trait {
    public let strategy: any PoseStrategy
    public init(_ strategy: some PoseStrategy) { self.strategy = strategy }
    public static var standard: UsesPose { UsesPose(NeutralPose()) }
}

/// The cat purrs (sound and whisker tremble).
public struct Purrs: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: Purrs { Purrs(false) }
}

/// Reports the in-the-zone focus while in this mode.
public struct ShowsFocus: Trait, Equatable {
    public let on: Bool
    public init(_ on: Bool) { self.on = on }
    public static var standard: ShowsFocus { ShowsFocus(false) }
}

/// The menu's status line for the mode.
public struct StatusText: Trait, Equatable {
    public let text: String
    public init(_ text: String) { self.text = text }
    public static var standard: StatusText { StatusText(String(localized: "Keeping you company")) }
}

extension FrameRatePreference: Trait {
    public static var standard: FrameRatePreference { .calm }
}

extension AnimationLifecycle: Trait {
    public static var standard: AnimationLifecycle { AnimationLifecycle() }
}
