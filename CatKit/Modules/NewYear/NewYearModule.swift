import Foundation

public extension ModuleID {
    static let newYear = ModuleID("newYear")
}

/// New Year in the cat's corner: garlands of lights around the keyboard, a knitted holiday scarf,
/// and on New Year's Eve fireworks, a countdown on the number row and a midnight finale.
public struct NewYearModule: BehaviorModule {
    public var id: ModuleID { .newYear }
    public var title: String { String(localized: "New Year") }
    public var summary: String { String(localized: "Garlands, a holiday scarf and fireworks at midnight.") }

    public init() {}

    /// 0 Around New Year (Dec 27 – Jan 7), 1 Holiday season (Dec 1 – Jan 15), 2 Always.
    public static let when = SettingKey<Double>(.newYear, "when", default: 0)
    public static let garlands = SettingKey<Bool>(.newYear, "garlands", default: true)
    /// Index into `GarlandLights.sets`.
    public static let colors = SettingKey<Double>(.newYear, "colors", default: 0)
    /// 0 Combination, then the seven modes of a classic light-string controller (`GarlandLights`).
    public static let lightMode = SettingKey<Double>(.newYear, "lightMode", default: 0)
    public static let scarf = SettingKey<Bool>(.newYear, "scarf", default: true)
    public static let fireworks = SettingKey<Bool>(.newYear, "fireworks", default: true)

    public var settings: [SettingSpec] {
        [
            SettingSpec(Self.when, title: String(localized: "When"), kind: .choice([
                (String(localized: "Around New Year (Dec 27 – Jan 7)"), 0),
                (String(localized: "Holiday season (Dec 1 – Jan 15)"), 1),
                (String(localized: "Always"), 2),
            ])),
            SettingSpec(Self.garlands, title: String(localized: "Garlands")),
            SettingSpec(Self.colors, title: String(localized: "Garland colors"), kind: .choice([
                (String(localized: "Classic multicolor"), 0), (String(localized: "Warm white"), 1),
                (String(localized: "Cool white"), 2), (String(localized: "Red & green"), 3),
                (String(localized: "Blue & silver"), 4), (String(localized: "Gold"), 5),
            ]), shownWhen: Self.garlands),
            SettingSpec(Self.lightMode, title: String(localized: "Light mode"), kind: .choice([
                (String(localized: "Combination (cycles through all)"), 0), (String(localized: "Steady"), 1),
                (String(localized: "Twinkle"), 2), (String(localized: "Slow fade"), 3), (String(localized: "Chase"), 4),
                (String(localized: "In waves"), 5), (String(localized: "Alternating flash"), 6),
                (String(localized: "Random sparkle"), 7),
            ]), shownWhen: Self.garlands),
            SettingSpec(Self.scarf, title: String(localized: "Holiday scarf")),
            SettingSpec(Self.fireworks, title: String(localized: "Fireworks"),
                        footnote: String(localized: "Fireworks from 6 pm on New Year's Eve, the countdown on the number row and the midnight finale; every evening with Always.")),
        ]
    }

    /// Whether the scarf and garlands are up, by the person's choice: always, the holiday season,
    /// or Dec 27 – Jan 7.
    public static func decorated(_ facts: BrainFacts) -> Bool {
        let day = facts[CalendarDay.self]
        switch facts.config.modules[when] {
        case 2: return true
        case 1: return day.within(from: (12, 1), through: (1, 15))
        default: return day.within(from: (12, 27), through: (1, 7))
        }
    }

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(prop: Garland())
        catalog.add(prop: HolidayScarf())
        catalog.add(prop: Fireworks())
        catalog.add(projection: NewYearProjection())
        catalog.add(reaction: GlanceUpRule())
        catalog.add(.newYearsEve)
        catalog.add(.holdSparkler)
        catalog.add(prop: Countdown())
        catalog.add(prop: Sparkler())
    }
}
