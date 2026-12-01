import Foundation

public extension ModuleID {
    static let breakReminders = ModuleID("breakReminders")
}

/// A stretch and a look to suggest a break after a long typing session.
public struct BreakRemindersModule: BehaviorModule {
    public var id: ModuleID { .breakReminders }
    public var title: String { String(localized: "Break reminders") }
    public var summary: String { String(localized: "After long stretches of typing, the cat stretches and looks at you.") }
    public var enabledByDefault: Bool { false }

    /// Seconds of continuous typing before the nudge.
    public static let every = SettingKey<Double>(.breakReminders, "every", default: 50 * 60)

    public var settings: [SettingSpec] {
        [
            SettingSpec(Self.every, title: String(localized: "Every"), kind: .choice([
                (String(localized: "25 minutes"), 25 * 60), (String(localized: "50 minutes"), 50 * 60),
                (String(localized: "1 hour 30 minutes"), 90 * 60),
            ])),
        ]
    }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(.breakNudge)
        catalog.add(clip: .bigStretch)
    }
}
