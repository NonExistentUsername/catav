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

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(.breakNudge)
        catalog.add(clip: .bigStretch)
    }
}
