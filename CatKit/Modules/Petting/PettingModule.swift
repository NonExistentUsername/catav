import Foundation

public extension ModuleID {
    static let petting = ModuleID("petting")
}

/// Being stroked: purring and kneading.
public struct PettingModule: BehaviorModule {
    public var id: ModuleID { .petting }
    public var title: String { String(localized: "Petting") }
    public var summary: String { String(localized: "Stroke the cat by moving the pointer back and forth over its head.") }

    public static let purr = SettingKey<Bool>(.petting, "purr", default: false)
    public static let purrVolume = SettingKey<Double>(.petting, "purrVolume", default: 0.5)

    public var settings: [SettingSpec] {
        [
            SettingSpec(Self.purr, title: String(localized: "Purr when petted")),
            SettingSpec(Self.purrVolume, title: String(localized: "Volume"), kind: .slider(0.05...1), shownWhen: Self.purr),
        ]
    }

    public init() {}

    public func register(into catalog: inout CatalogBuilder) {
        catalog.add(.petting)
        catalog.add(clip: .knead)
    }
}
