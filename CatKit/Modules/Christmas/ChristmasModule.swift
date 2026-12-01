import Foundation

public extension ModuleID {
    static let christmas = ModuleID("christmas")
}

/// Christmas: a Santa hat and gentle snow, around Christmas or as the person chooses.
public struct ChristmasModule: BehaviorModule {
    public var id: ModuleID { .christmas }
    public var title: String { String(localized: "Christmas") }
    public var summary: String { String(localized: "A Santa hat and gentle snow around Christmas.") }

    public init() {}

    /// 0 Around Christmas (Dec 20–26), 1 Holiday season (Dec 1 – Jan 15), 2 Always.
    public static let when = SettingKey<Double>(.christmas, "when", default: 0)
    public static let hat = SettingKey<Bool>(.christmas, "hat", default: true)
    public static let snow = SettingKey<Bool>(.christmas, "snow", default: true)

    public var settings: [SettingSpec] {
        [
            SettingSpec(Self.when, title: String(localized: "When"), kind: .choice([
                (String(localized: "Around Christmas (Dec 20–26)"), 0),
                (String(localized: "Holiday season (Dec 1 – Jan 15)"), 1),
                (String(localized: "Always"), 2),
            ])),
            SettingSpec(Self.hat, title: String(localized: "Santa hat")),
            SettingSpec(Self.snow, title: String(localized: "Snow")),
        ]
    }

    /// Whether it's Christmas by the person's choice: always, the holiday season, or Dec 20–26.
    public static func isActive(_ facts: BrainFacts) -> Bool {
        let day = facts[CalendarDay.self]
        switch facts.config.modules[when] {
        case 2: return true
        case 1: return day.within(from: (12, 1), through: (1, 15))
        default: return day.within(from: (12, 20), through: (12, 26))
        }
    }

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: ChristmasProjection())
        catalog.add(prop: SantaHat())
        catalog.add(prop: FallingSnow())
        catalog.add(prop: SettledSnow())
        catalog.add(layer: LayerSpec(name: "snowShake") { _, _ in SnowShakeLayer() }, after: "props")
    }
}
