import Foundation

public extension ModuleID {
    static let routines = ModuleID("routines")
}

/// While the person is away the cat lives its day: it eats from a bowl, washes thoroughly, visits
/// the litter box and naps, waking now and then between naps for a routine.
public struct RoutinesModule: BehaviorModule {
    public var id: ModuleID { .routines }
    public var title: String { String(localized: "Routines while you're away") }
    public var summary: String { String(localized: "Eats, washes and visits the litter box between naps.") }

    public init() {}

    /// 0 Rarely, 1 Sometimes, 2 Often.
    public static let often = SettingKey<Double>(.routines, "often", default: 1)
    public static let eats = SettingKey<Bool>(.routines, "eats", default: true)
    public static let washes = SettingKey<Bool>(.routines, "washes", default: true)
    public static let litter = SettingKey<Bool>(.routines, "litter", default: true)
    public static let paperClip = SettingKey<Bool>(.routines, "paperClip", default: true)

    public var settings: [SettingSpec] {
        [
            SettingSpec(Self.often, title: String(localized: "How often"), kind: .choice([
                (String(localized: "Rarely"), 0), (String(localized: "Sometimes"), 1), (String(localized: "Often"), 2),
            ])),
            SettingSpec(Self.eats, title: String(localized: "Eats")),
            SettingSpec(Self.washes, title: String(localized: "Washes")),
            SettingSpec(Self.litter, title: String(localized: "Visits the litter box")),
            SettingSpec(Self.paperClip, title: String(localized: "Plays with a paper clip")),
        ]
    }

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: RoutinesProjection())
        catalog.add(.routine)
        catalog.add(.eatMeal)
        catalog.add(.wash)
        catalog.add(.litterTrip)
        catalog.add(.batPaperClip)
        catalog.add(prop: FoodBowl())
        catalog.add(prop: LitterPuffs())
        catalog.add(prop: PaperClip())
    }
}
