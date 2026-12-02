import Foundation

public extension ModuleID {
    static let nightEyes = ModuleID("nightEyes")
}

/// After sunset where the Mac is (or where the person said), the cat and its keyboard dim and only
/// its eyes and the lit keys glow.
public struct NightEyesModule: BehaviorModule {
    public var id: ModuleID { .nightEyes }
    public var title: String { String(localized: "Night eyes") }
    public var summary: String { String(localized: "After dark, only its eyes and the keys glow.") }

    /// 0: after sunset; 1: always.
    public static let when = SettingKey<Double>(.nightEyes, "when", default: 0)
    public static let located = SettingKey<Bool>(.nightEyes, "located", default: false)
    public static let latitude = SettingKey<Double>(.nightEyes, "latitude", default: 0)
    public static let longitude = SettingKey<Double>(.nightEyes, "longitude", default: 0)
    /// How far the fur and keyboard dim at full night.
    public static let dim: CGFloat = 0.55

    public var settings: [SettingSpec] {
        [SettingSpec(Self.when, title: String(localized: "When"), kind: .choice([
            (String(localized: "After sunset"), 0), (String(localized: "Always"), 1),
         ])),
         SettingSpec(location: Self.located, latitude: Self.latitude, longitude: Self.longitude,
                     title: String(localized: "Location"),
                     footnote: String(localized: "Your location stays on this Mac. Without it, Catav estimates sunset from your time zone."))]
    }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(projection: NightProjection())
        catalog.add(prop: NightLight())
    }
}
