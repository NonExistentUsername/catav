import Foundation

public extension ModuleID {
    static let welcomeBack = ModuleID("welcomeBack")
}

/// A greeting when the person comes back after hours away (a key, the pointer, a stroke). A cat that
/// slept through the absence greets instead of startling.
public struct WelcomeBackModule: BehaviorModule {
    public var id: ModuleID { .welcomeBack }
    public var title: String { String(localized: "Welcome back") }
    public var summary: String { String(localized: "Greets you when you’re back after hours away.") }

    public static let after = SettingKey<Double>(.welcomeBack, "after", default: 7200)

    public var settings: [SettingSpec] {
        [SettingSpec(Self.after, title: String(localized: "Away for"), kind: .choice([
            (String(localized: "1 hour"), 3600), (String(localized: "2 hours"), 7200), (String(localized: "4 hours"), 14400),
        ]))]
    }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: WelcomeBackProjection())
        catalog.add(reaction: WelcomeBackRule())
    }
}
