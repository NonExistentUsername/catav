import Foundation

public extension ModuleID {
    static let popcorn = ModuleID("popcorn")
}

/// Popcorn while the person watches a video: the viewing session, the watching mood, snacking and
/// refills, and the bucket beside the keyboard. Everything popcorn lives in this folder; this is
/// the one place it plugs into a catalog.
public struct PopcornModule: BehaviorModule {
    public var id: ModuleID { .popcorn }
    public var title: String { String(localized: "Popcorn while watching videos") }
    public var summary: String { String(localized: "Snacks beside the keyboard while a video plays — tea in winter.") }

    /// What to snack on: 0 Auto (tea in winter), 1 Popcorn, 2 Tea.
    public static let snack = SettingKey<Double>(.popcorn, "snack", default: 0)

    public var settings: [SettingSpec] {
        [SettingSpec(Self.snack, title: String(localized: "Snack"), kind: .choice([
            (String(localized: "Auto (tea in winter)"), 0), (String(localized: "Popcorn"), 1), (String(localized: "Tea"), 2),
        ]))]
    }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(.watchingVideo)
        catalog.add(.eatPopcorn)
        catalog.add(.refillPopcorn)
        catalog.add(.sipTea)
        catalog.add(.refillTea)
        catalog.add(projection: PopcornProjection())
        catalog.add(prop: PopcornBucket())
        catalog.add(prop: TeaMug())
        catalog.add(layer: SnackMotionLayer.popcorn, after: "props")
        catalog.add(layer: SnackMotionLayer.tea, after: "popcornMotion")
    }
}
