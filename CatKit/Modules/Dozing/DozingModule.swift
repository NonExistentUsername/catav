import Foundation

public extension ModuleID {
    static let dozing = ModuleID("dozing")
}

/// After a long stretch of typing the cat nods off at the keys while its paws keep typing; it
/// jerks awake now and then, and is caught napping when you stop.
public struct DozingModule: BehaviorModule {
    public var id: ModuleID { .dozing }
    public var title: String { String(localized: "Dozing off while typing") }
    public var summary: String { String(localized: "After a long stretch of typing, the cat nods off at the keys — its paws keep typing.") }

    public init() {}

    /// Seconds of typing (pauses under 2 minutes don't break it) before it nods off; half at bedtime.
    public static let after = SettingKey<Double>(.dozing, "after", default: 2700)

    public var settings: [SettingSpec] {
        [SettingSpec(Self.after, title: String(localized: "Nods off after"), kind: .choice([
            (String(localized: "20 minutes of typing"), 1200), (String(localized: "45 minutes of typing"), 2700),
            (String(localized: "90 minutes of typing"), 5400),
        ]))]
    }

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: DozeProjection())
        catalog.add(.dozingAtKeys)
        catalog.add(layer: LayerSpec(name: "dozeBob") { _, _ in DozeBobLayer() }, after: "modePose")
    }
}
